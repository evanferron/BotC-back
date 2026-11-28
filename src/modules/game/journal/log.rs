//! Écriture du journal de la partie (`game_events`).

use diesel_async::AsyncPgConnection;
use uuid::Uuid;

use crate::common::error::ApiError;
use crate::db::game::model::Game;
use crate::db::game_event::model::{EventAudience, NewGameEvent};
use crate::db::game_event::repository::GameEventRepository;
use crate::modules::realtime::notify;

/// Ajoute un événement au journal de la partie.
/// À appeler dans la transaction de l'action, après le verrou sur la partie. Son public décide
/// aussi qui reçoit le signal temps réel d'une action restreinte aux personnes concernées
/// (`realtime::notify`).
pub(crate) async fn log_event(
    conn: &mut AsyncPgConnection,
    game: &Game,
    event_type: &str,
    audience: EventAudience,
    player_id: Option<Uuid>,
    actor_user_id: Uuid,
    payload: serde_json::Value,
) -> Result<(), ApiError> {
    notify::event_logged(audience, player_id);
    let seq = GameEventRepository::next_seq(conn, game.id).await?;
    GameEventRepository::create(
        conn,
        NewGameEvent {
            game_id: game.id,
            seq,
            round_number: game.current_round,
            event_type: event_type.to_string(),
            audience,
            player_id,
            actor_user_id: Some(actor_user_id),
            payload,
        },
    )
    .await?;
    Ok(())
}

/// Ajoute un événement public au journal de la partie.
pub(crate) async fn log_public_event(
    conn: &mut AsyncPgConnection,
    game: &Game,
    event_type: &str,
    actor_user_id: Uuid,
    payload: serde_json::Value,
) -> Result<(), ApiError> {
    log_event(
        conn,
        game,
        event_type,
        EventAudience::Public,
        None,
        actor_user_id,
        payload,
    )
    .await
}
