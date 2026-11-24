//! Pause, transfert du rôle de conteur, fermeture de la table, départ d'un joueur en cours de partie.

use chrono::Utc;
use diesel_async::{AsyncConnection, AsyncPgConnection};
use uuid::Uuid;

use crate::common::error::{ApiError, ErrorCode};
use crate::db::game::model::{Game, GameChangeset, GameStatus};
use crate::db::game::repository::GameRepository;
use crate::db::game_player::model::{GamePlayer, GamePlayerChangeset};
use crate::db::game_player::repository::GamePlayerRepository;
use crate::db::repository::prelude::*;
use crate::modules::game::service::{game_not_found, log_public_event, require_storyteller};
use crate::modules::realtime::notify;

/// Raison affichée quand le conteur ferme la table.
pub const CLOSED_REASON: &str = "Table fermée par le conteur";

/// Partie en train d'être jouée : rôles distribués, pas encore terminée.
pub(crate) fn is_being_played(status: GameStatus) -> bool {
    matches!(
        status,
        GameStatus::FirstNight
            | GameStatus::Day
            | GameStatus::Council
            | GameStatus::Voting
            | GameStatus::Night
    )
}

/// Le conteur met la partie en pause. Sans effet si elle l'est déjà.
pub async fn pause(conn: &mut AsyncPgConnection, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    set_paused(conn, user_id, id, true).await
}

/// Le conteur reprend la partie. Sans effet si elle n'était pas en pause.
pub async fn resume(conn: &mut AsyncPgConnection, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    set_paused(conn, user_id, id, false).await
}

async fn set_paused(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    paused: bool,
) -> Result<(), ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_game(conn, id).await?;
        require_storyteller(conn, &game, user_id, "pause the game").await?;
        if matches!(game.status, GameStatus::Lobby | GameStatus::Ended) {
            return Err(ApiError::new(ErrorCode::WrongPhase)
                .with_detail("Only a game in progress can be paused"));
        }
        if game.paused_at.is_some() == paused {
            return Ok(());
        }
        let changeset = GameChangeset {
            paused_at: Some(paused.then(Utc::now)),
            ..Default::default()
        };
        let game = GameRepository::update(conn, game.id, changeset).await?;
        let event = if paused {
            "game_paused"
        } else {
            "game_resumed"
        };
        log_public_event(conn, &game, event, user_id, serde_json::json!({})).await
    })
    .await
}

/// Le conteur passe la main à un joueur : ce joueur quitte sa place (son rôle reste au grimoire)
/// et devient le conteur ; l'ancien conteur n'a plus accès à la partie. La pause est conservée.
pub async fn transfer_storyteller(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    player_id: Uuid,
) -> Result<(), ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_game(conn, id).await?;
        require_storyteller(conn, &game, user_id, "hand over the storyteller role").await?;
        let player = active_player(conn, &game, player_id).await?;
        remove_from_table(conn, &game, &player, user_id, "player_left_table").await?;
        let changeset = GameChangeset {
            storyteller_id: Some(player.user_id),
            ..Default::default()
        };
        let game = GameRepository::update(conn, game.id, changeset).await?;
        // L'ancien conteur perd l'accès ; le nouveau garde ses écrans, mais en tant que conteur
        notify::revoke(game.id, user_id);
        notify::reconnect(game.id, player.user_id);
        log_public_event(
            conn,
            &game,
            "storyteller_transferred",
            user_id,
            serde_json::json!({ "player_id": player.id, "from_user_id": user_id }),
        )
        .await
    })
    .await
}

/// Le conteur ferme la table : la partie se termine pour tous, sans vainqueur.
pub async fn close(conn: &mut AsyncPgConnection, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_game(conn, id).await?;
        require_storyteller(conn, &game, user_id, "close the table").await?;
        if game.status == GameStatus::Ended {
            return Err(
                ApiError::new(ErrorCode::WrongPhase).with_detail("The game is already over")
            );
        }
        let changeset = GameChangeset {
            status: Some(GameStatus::Ended),
            winner: Some(None),
            end_reason: Some(Some(CLOSED_REASON.to_string())),
            paused_at: Some(None),
            ..Default::default()
        };
        let game = GameRepository::update(conn, game.id, changeset).await?;
        log_public_event(conn, &game, "table_closed", user_id, serde_json::json!({})).await
    })
    .await
}

/// Retire un joueur de la table en cours de partie, ou le supprime avant la distribution. Sa place
/// et son rôle restent au grimoire : le conteur agit pour lui (choisir à sa place la nuit).
pub(crate) async fn remove_from_table(
    conn: &mut AsyncPgConnection,
    game: &Game,
    player: &GamePlayer,
    user_id: Uuid,
    event: &str,
) -> Result<(), ApiError> {
    match game.status {
        GameStatus::Lobby => {
            GamePlayerRepository::delete(conn, player.id).await?;
        }
        status if is_being_played(status) => {
            let changeset = GamePlayerChangeset {
                left_at: Some(Some(Utc::now())),
                ..Default::default()
            };
            GamePlayerRepository::update(conn, player.id, changeset).await?;
        }
        GameStatus::Distribution => {
            return Err(ApiError::new(ErrorCode::WrongPhase)
                .with_detail("Wait until every card has been picked"));
        }
        _ => {
            return Err(ApiError::new(ErrorCode::WrongPhase).with_detail("The game is over"));
        }
    }
    // Ses écrans ouverts se ferment : il n'est plus membre de la partie
    notify::revoke(game.id, player.user_id);
    log_public_event(
        conn,
        game,
        event,
        user_id,
        serde_json::json!({ "player_id": player.id }),
    )
    .await
}

/// Joueur de la partie encore à table.
async fn active_player(
    conn: &mut AsyncPgConnection,
    game: &Game,
    player_id: Uuid,
) -> Result<GamePlayer, ApiError> {
    GamePlayerRepository::find_by_id(conn, player_id)
        .await?
        .filter(|p| p.game_id == game.id && p.left_at.is_none())
        .ok_or_else(|| ApiError::new(ErrorCode::PlayerNotFound))
}

async fn lock_game(conn: &mut AsyncPgConnection, id: Uuid) -> Result<Game, ApiError> {
    GameRepository::find_by_id_for_update(conn, id)
        .await?
        .ok_or_else(game_not_found)
}
