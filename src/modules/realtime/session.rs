//! Déroulé d'une connexion : `hello` (token + partie), abonnement, relais des signaux jusqu'à la
//! fermeture par le client, le serveur, l'arrêt, la perte d'accès à la partie ou l'expiration du
//! token.

use std::time::Duration;

use axum::extract::ws::{Message, WebSocket};
use tokio::sync::broadcast::error::RecvError;
use tokio::time::Instant;
use uuid::Uuid;

use crate::common::error::{ApiError, ErrorCode};
use crate::common::jwt::verify_token;
use crate::common::state::AppState;
use crate::db::game::repository::GameRepository;
use crate::db::repository::prelude::*;
use crate::modules::game::service::{Membership, find_membership, game_not_found};
use crate::modules::realtime::dto::{ClientMessage, ServerMessage};
use crate::modules::realtime::hub::{Member, Signal};

/// Délai laissé au client pour envoyer son `hello`.
const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
/// Ping régulier : garde la connexion ouverte à travers les proxys qui coupent les connexions
/// muettes, et détecte les clients disparus (l'envoi finit par échouer).
const PING_INTERVAL: Duration = Duration::from_secs(25);

/// Connexion acceptée par le `hello`.
struct Subscription {
    game_id: Uuid,
    member: Member,
    /// Expiration du token d'accès : la connexion se ferme alors sur `TOKEN_EXPIRED`.
    expires_at: Instant,
}

pub(super) async fn run(mut socket: WebSocket, state: AppState) {
    let subscription = match hello(&mut socket, &state).await {
        Ok(subscription) => subscription,
        Err(code) => {
            close_with(&mut socket, code).await;
            return;
        }
    };
    let (game_id, member) = (subscription.game_id, subscription.member);

    let hub = state.realtime.clone();
    let Some(mut connection) = hub.connect(game_id, member.user_id) else {
        close_with(&mut socket, ErrorCode::RateLimited).await;
        return;
    };
    // Présence : la table voit si le conteur est là, le conteur voit qui est en ligne
    if connection.came_online {
        hub.presence_changed(game_id, &member);
    }
    // `subscribed` fait déjà tout recharger : les signaux arrivés d'ici là sont inutiles
    while connection.signals.try_recv().is_ok() {}
    relay(&mut socket, connection.signals, &state, &subscription).await;
    // Le `Receiver` est détruit à la fin de `relay`
    if hub.disconnect(game_id, member.user_id) {
        hub.presence_changed(game_id, &member);
    }
}

/// Attend le `hello`, vérifie le token et l'appartenance à la partie.
async fn hello(socket: &mut WebSocket, state: &AppState) -> Result<Subscription, ErrorCode> {
    let text = loop {
        match tokio::time::timeout(HELLO_TIMEOUT, socket.recv()).await {
            Err(_) => return Err(ErrorCode::Unauthorized),
            Ok(None | Some(Err(_))) => return Err(ErrorCode::Unauthorized),
            Ok(Some(Ok(Message::Text(text)))) => break text,
            Ok(Some(Ok(Message::Close(_)))) => return Err(ErrorCode::Unauthorized),
            // Ping, pong ou binaire : on attend toujours le hello
            Ok(Some(Ok(_))) => {}
        }
    };
    let ClientMessage::Hello { token, game_id } =
        serde_json::from_str(text.as_str()).map_err(|_| ErrorCode::MalformedJson)?;
    let claims = verify_token(&token, &state.config.jwt.secret).map_err(|e| e.code())?;
    let mut conn = state
        .pool
        .get()
        .await
        .map_err(|e| ApiError::from(e).code())?;
    let game = GameRepository::find_by_id(&mut conn, game_id)
        .await
        .map_err(|e| e.code())?
        .ok_or_else(|| game_not_found().code())?;
    let member = match find_membership(&mut conn, &game, claims.sub)
        .await
        .map_err(|e| e.code())?
    {
        Some(Membership::Storyteller) => Member {
            user_id: claims.sub,
            player_id: None,
            storyteller: true,
        },
        Some(Membership::Player(player)) => Member {
            user_id: claims.sub,
            player_id: Some(player.id),
            storyteller: false,
        },
        None => return Err(game_not_found().code()),
    };
    // `exp` est vérifié : il est dans le futur
    let remaining = u64::try_from(claims.exp - chrono::Utc::now().timestamp()).unwrap_or(0);
    Ok(Subscription {
        game_id,
        member,
        expires_at: Instant::now() + Duration::from_secs(remaining),
    })
}

/// Relaie les signaux qui concernent ce membre jusqu'à la fermeture.
async fn relay(
    socket: &mut WebSocket,
    mut signals: tokio::sync::broadcast::Receiver<Signal>,
    state: &AppState,
    subscription: &Subscription,
) {
    let (game_id, member) = (subscription.game_id, &subscription.member);
    if send(socket, &ServerMessage::Subscribed { game_id })
        .await
        .is_err()
    {
        return;
    }
    let mut closing = state.realtime.closing();
    if *closing.borrow() {
        let _ = socket.send(Message::Close(None)).await;
        return;
    }
    let mut ping = tokio::time::interval(PING_INTERVAL);
    ping.tick().await; // le premier tick est immédiat

    let expiry = tokio::time::sleep_until(subscription.expires_at);
    tokio::pin!(expiry);

    loop {
        tokio::select! {
            signal = signals.recv() => match signal {
                Ok(Signal::Changed(audience)) if !audience.includes(member) => {}
                // En retard : des signaux ont sauté, un seul suffit pour tout recharger
                Ok(Signal::Changed(_)) | Err(RecvError::Lagged(_)) => {
                    if send(socket, &ServerMessage::GameChanged { game_id }).await.is_err() {
                        return;
                    }
                }
                // Plus membre de la partie (exclu, parti, conteur remplacé)
                Ok(Signal::Revoked(user_id)) if user_id == member.user_id => {
                    close_with(socket, ErrorCode::GameNotFound).await;
                    return;
                }
                // Place changée : le client se reconnecte et renvoie son `hello`
                Ok(Signal::Reconnect(user_id)) if user_id == member.user_id => {
                    let _ = socket.send(Message::Close(None)).await;
                    return;
                }
                Ok(Signal::Revoked(_) | Signal::Reconnect(_)) => {}
                Err(RecvError::Closed) => return,
            },
            // Le client rafraîchit son token et se reconnecte (le `hello` exige un token valide)
            () = &mut expiry => {
                close_with(socket, ErrorCode::TokenExpired).await;
                return;
            }
            message = socket.recv() => match message {
                // Les pings du client reçoivent leur pong automatiquement ; le reste est ignoré
                Some(Ok(Message::Close(_)) | Err(_)) | None => return,
                Some(Ok(_)) => {}
            },
            _ = ping.tick() => {
                if socket.send(Message::Ping(Default::default())).await.is_err() {
                    return;
                }
            }
            // Seule transition possible : vers `true`, l'arrêt du serveur
            _ = closing.changed() => {
                let _ = socket.send(Message::Close(None)).await;
                return;
            }
        }
    }
}

/// Envoie l'erreur au client, puis ferme la connexion.
async fn close_with(socket: &mut WebSocket, code: ErrorCode) {
    let _ = send(socket, &ServerMessage::Error { code }).await;
    let _ = socket.send(Message::Close(None)).await;
}

async fn send(socket: &mut WebSocket, message: &ServerMessage) -> Result<(), axum::Error> {
    let text = serde_json::to_string(message).map_err(axum::Error::new)?;
    socket.send(Message::Text(text.into())).await
}
