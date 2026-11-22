//! Fin de partie et révélation des rôles.

use diesel_async::{AsyncConnection, AsyncPgConnection};
use uuid::Uuid;

use crate::common::error::{ApiError, ErrorCode};
use crate::db::game::model::{GameChangeset, GameStatus};
use crate::db::game::repository::GameRepository;
use crate::db::game_player::repository::GamePlayerRepository;
use crate::modules::game::dto::RoleSummary;
use crate::modules::game::end::dto::{
    EndGameRequest, EndGameResponse, RevealedPlayer, SummaryResponse,
};
use crate::modules::game::service::{
    game_not_found, load_game_for_member, load_roles, log_public_event, require_storyteller,
};

/// Le conteur déclare la fin : camp vainqueur et raison. Sur une partie déjà terminée, la même
/// action corrige le camp ou la raison (design/C6-Fin, écran 18b : « Changer le camp »).
pub async fn end_game(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    payload: EndGameRequest,
) -> Result<EndGameResponse, ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = GameRepository::find_by_id_for_update(conn, id)
            .await?
            .ok_or_else(game_not_found)?;
        require_storyteller(conn, &game, user_id, "end the game").await?;
        if matches!(game.status, GameStatus::Lobby | GameStatus::Distribution) {
            return Err(
                ApiError::new(ErrorCode::WrongPhase).with_detail("The game has not started yet")
            );
        }
        let reason = payload
            .reason
            .map(|r| r.trim().to_string())
            .filter(|r| !r.is_empty());
        let was_ended = game.status == GameStatus::Ended;
        let game = GameRepository::update(
            conn,
            game.id,
            GameChangeset {
                status: Some(GameStatus::Ended),
                winner: Some(Some(payload.winner)),
                end_reason: Some(reason.clone()),
                ..Default::default()
            },
        )
        .await?;
        let event = if was_ended {
            "game_result_corrected"
        } else {
            "game_ended"
        };
        log_public_event(
            conn,
            &game,
            event,
            user_id,
            serde_json::json!({ "winner": payload.winner, "reason": reason }),
        )
        .await?;
        Ok(EndGameResponse {
            game_status: game.status,
            winner: payload.winner,
            reason,
        })
    })
    .await
}

/// Récapitulatif d'une partie terminée : camp vainqueur et tous les rôles. Refusé avant la fin,
/// pour ne jamais révéler un rôle en cours de partie.
pub async fn get_summary(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<SummaryResponse, ApiError> {
    let game = load_game_for_member(conn, id, user_id).await?;
    if game.status != GameStatus::Ended {
        return Err(ApiError::new(ErrorCode::WrongPhase)
            .with_detail("Roles are only revealed once the game has ended"));
    }
    let roles = load_roles(conn, &game.script_id).await?;
    let summary = |role_id: Option<&str>| role_id.and_then(|r| roles.get(r)).map(RoleSummary::from);
    let mut players = GamePlayerRepository::find_by_game_with_pseudo(conn, game.id).await?;
    players.sort_by_key(|(p, _)| p.seat_position.unwrap_or(i32::MAX));
    Ok(SummaryResponse {
        winner: game.winner,
        reason: game.end_reason,
        rounds: game.current_round,
        players: players
            .into_iter()
            .map(|(player, pseudo)| RevealedPlayer {
                id: player.id,
                pseudo,
                seat_position: player.seat_position,
                is_alive: player.is_alive,
                role: summary(player.role_id.as_deref()),
                shown_role: summary(player.shown_role_id.as_deref()),
                alignment: player.current_alignment,
            })
            .collect(),
    })
}
