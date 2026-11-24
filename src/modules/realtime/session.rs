//! Déroulé d'une connexion : `hello` (token + partie), abonnement, relais des signaux jusqu'à la
//! fermeture par le client, le serveur ou l'arrêt.

use std::time::Duration;

use axum::extract::ws::{Message, WebSocket};
use tokio::sync::broadcast::error::RecvError;
use uuid::Uuid;

use crate::common::error::{ApiError, ErrorCode};
use crate::common::jwt::verify_token;
use crate::common::state::AppState;
use crate::modules::game::service::load_game_for_member;
use crate::modules::realtime::dto::{ClientMessage, ServerMessage};

/// Délai laissé au client pour envoyer son `hello`.
const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
/// Ping régulier : garde la connexion ouverte à travers les proxys qui coupent les connexions
/// muettes, et détecte les clients disparus (l'envoi finit par échouer).
const PING_INTERVAL: Duration = Duration::from_secs(25);

pub(super) async fn run(mut socket: WebSocket, state: AppState) {
    let (game_id, user_id) = match hello(&mut socket, &state).await {
        Ok(member) => member,
        Err(code) => {
            let _ = send(&mut socket, &ServerMessage::Error { code }).await;
            let _ = socket.send(Message::Close(None)).await;
            return;
        }
    };

    let hub = state.realtime.clone();
    let Some(mut connection) = hub.connect(game_id, user_id) else {
        let code = ErrorCode::RateLimited;
        let _ = send(&mut socket, &ServerMessage::Error { code }).await;
        let _ = socket.send(Message::Close(None)).await;
        return;
    };
    // Présence : la table voit qui est en ligne (conteur déconnecté, joueurs absents)
    if connection.came_online {
        hub.publish(game_id);
    }
    // `subscribed` fait déjà tout recharger : les signaux arrivés d'ici là sont inutiles
    while connection.signals.try_recv().is_ok() {}
    relay(&mut socket, connection.signals, &state, game_id).await;
    // Le `Receiver` est détruit à la fin de `relay`
    if hub.disconnect(game_id, user_id) {
        hub.publish(game_id);
    }
}

/// Attend le `hello`, vérifie le token et l'appartenance à la partie : (partie, compte).
async fn hello(socket: &mut WebSocket, state: &AppState) -> Result<(Uuid, Uuid), ErrorCode> {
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
    load_game_for_member(&mut conn, game_id, claims.sub)
        .await
        .map_err(|e| e.code())?;
    Ok((game_id, claims.sub))
}

/// Relaie les signaux de la partie jusqu'à la fermeture.
async fn relay(
    socket: &mut WebSocket,
    mut signals: tokio::sync::broadcast::Receiver<()>,
    state: &AppState,
    game_id: Uuid,
) {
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

    loop {
        tokio::select! {
            signal = signals.recv() => match signal {
                // En retard : des signaux ont sauté, un seul suffit pour tout recharger
                Ok(()) | Err(RecvError::Lagged(_)) => {
                    if send(socket, &ServerMessage::GameChanged { game_id }).await.is_err() {
                        return;
                    }
                }
                Err(RecvError::Closed) => return,
            },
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

async fn send(socket: &mut WebSocket, message: &ServerMessage) -> Result<(), axum::Error> {
    let text = serde_json::to_string(message).map_err(axum::Error::new)?;
    socket.send(Message::Text(text.into())).await
}
