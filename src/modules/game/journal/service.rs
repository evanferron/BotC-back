//! Journal de la partie (tout, secret compris) et annulation de la dernière action du conteur.

use std::collections::HashMap;

use diesel_async::{AsyncConnection, AsyncPgConnection};
use uuid::Uuid;

use crate::common::error::{ApiError, ErrorCode};
use crate::db::game::repository::GameRepository;
use crate::db::game_event::model::EventAudience;
use crate::db::game_event::repository::GameEventRepository;
use crate::db::game_player::repository::GamePlayerRepository;
use crate::db::night_action::repository::NightActionRepository;
use crate::db::nomination::repository::NominationRepository;
use crate::db::player_message::repository::PlayerMessageRepository;
use crate::db::repository::prelude::*;
use crate::modules::game::journal::dto::{
    JournalEntry, JournalResponse, UndoResponse, UndoableAction,
};
use crate::modules::game::journal::format::{Context, describe, phase};
use crate::modules::game::service::{game_not_found, load_roles, log_event, require_storyteller};
use crate::modules::game::undo::{last_snapshot, restore};

/// Journal complet, du plus récent au plus ancien, et la dernière action annulable.
pub async fn get_journal(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<JournalResponse, ApiError> {
    let game = GameRepository::find_by_id(conn, id)
        .await?
        .ok_or_else(game_not_found)?;
    require_storyteller(conn, &game, user_id, "read the journal").await?;

    let roles = load_roles(conn, &game.script_id).await?;
    let ctx = Context {
        pseudos: GamePlayerRepository::find_by_game_with_pseudo(conn, game.id)
            .await?
            .into_iter()
            .map(|(p, pseudo)| (p.id, pseudo))
            .collect(),
        roles: &roles,
        steps: NightActionRepository::find_by_game(conn, game.id)
            .await?
            .into_iter()
            .map(|s| (s.id, s))
            .collect(),
        messages: PlayerMessageRepository::find_by_game(conn, game.id)
            .await?
            .into_iter()
            .map(|m| (m.id, m))
            .collect(),
        nominations: NominationRepository::find_by_game(conn, game.id)
            .await?
            .into_iter()
            .map(|n| (n.id, n))
            .collect::<HashMap<_, _>>(),
    };

    let mut entries: Vec<JournalEntry> = GameEventRepository::find_by_game(conn, game.id)
        .await?
        .iter()
        .filter_map(|event| {
            describe(&ctx, event).map(|(category, title, detail)| JournalEntry {
                seq: event.seq,
                at: event.created_at,
                phase: phase(category, event.round_number),
                category,
                title,
                detail,
                undone: event.is_undone,
            })
        })
        .collect();
    entries.reverse();

    let undo = last_snapshot(conn, game.id).await?.map(|s| UndoableAction {
        label: s.label,
        at: s.created_at,
    });
    Ok(JournalResponse { entries, undo })
}

/// Annule la dernière action du conteur : la partie revient à l'état d'avant, réponses des
/// joueurs comprises. Les événements défaits restent au journal, marqués annulés.
pub async fn undo(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<UndoResponse, ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = GameRepository::find_by_id_for_update(conn, id)
            .await?
            .ok_or_else(game_not_found)?;
        require_storyteller(conn, &game, user_id, "undo an action").await?;
        let snapshot = last_snapshot(conn, game.id)
            .await?
            .ok_or_else(|| ApiError::new(ErrorCode::NothingToUndo))?;
        restore(conn, game.id, &snapshot).await?;
        let game = GameRepository::find_by_id(conn, game.id)
            .await?
            .ok_or_else(game_not_found)?;
        log_event(
            conn,
            &game,
            "action_undone",
            EventAudience::Storyteller,
            None,
            user_id,
            serde_json::json!({ "label": snapshot.label }),
        )
        .await?;
        Ok(UndoResponse {
            label: snapshot.label,
        })
    })
    .await
}
