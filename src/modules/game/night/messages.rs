//! Messages du conteur à un joueur.

//! Moteur de nuit : le conteur déroule les réveils, les joueurs répondent, rien n'est public
//! avant le lever du jour.

use crate::modules::game::undo::take_snapshot;
use crate::modules::realtime::notify;

use diesel_async::{AsyncConnection, AsyncPgConnection};
use uuid::Uuid;

use crate::common::error::{ApiError, ErrorCode};
use crate::db::game::model::GameStatus;
use crate::db::game_event::model::EventAudience;
use crate::db::game_player::repository::GamePlayerRepository;
use crate::db::night_action::repository::NightActionRepository;
use crate::db::player_message::model::{MessageKind, NewPlayerMessage};
use crate::db::player_message::repository::PlayerMessageRepository;
use crate::db::repository::prelude::*;
use crate::modules::game::access::load_as_player;
use crate::modules::game::access::lock_as_storyteller_during_pause;
use crate::modules::game::access::wrong_phase;
use crate::modules::game::journal::log::log_event;
use crate::modules::game::night::choice::{ensure_player_in_game, ensure_role_in_script};
use crate::modules::game::night::dto::{MessageResponse, SendMessageRequest};
use crate::modules::game::roles::load_roles;

// ---------------------------------------------------------------------------
// Messages du conteur
// ---------------------------------------------------------------------------

/// Le conteur envoie une information privée à un joueur.
pub async fn send_message(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    recipient_id: Uuid,
    payload: SendMessageRequest,
) -> Result<MessageResponse, ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        // Informer un joueur reste possible pendant la pause : pas de `lock_game_as_storyteller`
        let game = lock_as_storyteller_during_pause(conn, id, user_id, "send a message").await?;
        take_snapshot(conn, &game, "Information envoyée").await?;
        if matches!(
            game.status,
            GameStatus::Lobby | GameStatus::Distribution | GameStatus::Ended
        ) {
            return Err(wrong_phase(
                "Messages can only be sent while the game is being played",
            ));
        }
        let players = GamePlayerRepository::find_by_game(conn, game.id).await?;
        if !players.iter().any(|p| p.id == recipient_id) {
            return Err(ApiError::new(ErrorCode::PlayerNotFound));
        }
        if let Some(step_id) = payload.night_action_id {
            NightActionRepository::find_by_id(conn, step_id)
                .await?
                .filter(|s| s.game_id == game.id)
                .ok_or_else(|| {
                    ApiError::new(ErrorCode::BadRequest).with_detail("Unknown night step")
                })?;
        }

        let content = payload
            .content
            .as_deref()
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(str::to_string);
        let bad = |msg: &str| Err(ApiError::new(ErrorCode::BadRequest).with_detail(msg));
        let data = match payload.kind {
            MessageKind::Text => {
                if content.is_none() {
                    return bad("A text message needs a content");
                }
                serde_json::json!({})
            }
            MessageKind::Players => {
                if payload.player_ids.is_empty() {
                    return bad("Show at least one player");
                }
                for player_id in &payload.player_ids {
                    ensure_player_in_game(&players, *player_id)?;
                }
                serde_json::json!({ "player_ids": payload.player_ids })
            }
            MessageKind::Roles => {
                if payload.role_ids.is_empty() {
                    return bad("Show at least one role");
                }
                let roles = load_roles(conn, &game.script_id).await?;
                for role_id in &payload.role_ids {
                    ensure_role_in_script(&roles, role_id)?;
                }
                serde_json::json!({ "role_ids": payload.role_ids })
            }
            MessageKind::Number => match payload.number {
                Some(number) => serde_json::json!({ "number": number }),
                None => return bad("A number message needs a number"),
            },
            MessageKind::YesNo => match payload.answer {
                Some(answer) => serde_json::json!({ "answer": answer }),
                None => return bad("A yes/no message needs an answer"),
            },
            MessageKind::TeamInfo => {
                return bad("Team information is sent by its night step");
            }
        };

        let message = PlayerMessageRepository::create(
            conn,
            NewPlayerMessage {
                game_id: game.id,
                recipient_id,
                night_action_id: payload.night_action_id,
                round_number: game.current_round,
                kind: payload.kind,
                content,
                payload: data,
            },
        )
        .await?;
        log_event(
            conn,
            &game,
            "storyteller_message",
            EventAudience::Player,
            Some(recipient_id),
            user_id,
            serde_json::json!({ "message_id": message.id }),
        )
        .await?;
        Ok(MessageResponse::from(message))
    })
    .await
}

/// Messages reçus par le joueur, du plus ancien au plus récent.
pub async fn get_messages(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<Vec<MessageResponse>, ApiError> {
    let (_, player) = load_as_player(conn, id, user_id, false).await?;
    Ok(PlayerMessageRepository::find_by_recipient(conn, player.id)
        .await?
        .into_iter()
        .map(MessageResponse::from)
        .collect())
}

/// Le joueur a lu un message (« Compris »).
pub async fn read_message(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    message_id: Uuid,
) -> Result<(), ApiError> {
    // Lire un message n'intéresse que son destinataire et le conteur : le signaler à la table
    // révélerait qui reçoit des informations
    notify::concerned_only(user_id);
    let (_, player) = load_as_player(conn, id, user_id, false).await?;
    let message = PlayerMessageRepository::find_by_id(conn, message_id)
        .await?
        .filter(|m| m.recipient_id == player.id)
        .ok_or_else(|| ApiError::new(ErrorCode::MessageNotFound))?;
    if message.read_at.is_none() {
        PlayerMessageRepository::mark_read(conn, message.id).await?;
    }
    Ok(())
}
