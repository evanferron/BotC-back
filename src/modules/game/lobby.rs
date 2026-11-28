//! Parties et lobby : créer, lister, rejoindre, quitter, exclure.

use diesel_async::{AsyncConnection, AsyncPgConnection};
use uuid::Uuid;

use crate::common::error::{ApiError, ErrorCode};
use crate::db::game::model::{GameStatus, NewGame};
use crate::db::game::repository::GameRepository;
use crate::db::repository::prelude::*;
use crate::modules::game::access::{lock_as_storyteller_during_pause, lock_game};
use crate::modules::game::table::service::remove_from_table;

use crate::db::game_kick::repository::GameKickRepository;
use crate::db::game_player::model::NewGamePlayer;
use crate::db::game_player::repository::GamePlayerRepository;
use crate::db::script::repository::ScriptRepository;
use crate::modules::game::access::{
    Membership, find_membership, game_not_found, load_game_for_member,
};
use crate::modules::game::dto::{
    CreateGameRequest, GameResponse, JoinGameRequest, JoinGameResponse, PlayerResponse,
};
use crate::modules::game::journal::log::log_public_event;
use crate::modules::game::undo::take_snapshot;

/// Génère un code de salle de 6 caractères hexadécimaux en majuscules.
fn generate_room_code() -> String {
    Uuid::new_v4().simple().to_string()[..6].to_uppercase()
}

// ---------------------------------------------------------------------------
// CRUD
// ---------------------------------------------------------------------------

/// Parties dont le compte est membre (conteur ou joueur), les plus récentes d'abord.
pub async fn get_all_by_user(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    params: PaginationParams,
) -> Result<PaginatedResponse<GameResponse>, ApiError> {
    let page = GameRepository::find_paginated_by_member(conn, user_id, params).await?;
    Ok(page.map(GameResponse::from))
}

/// Partie réservée à ses membres : `NotFound` pour les autres.
pub async fn get_by_id(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<GameResponse, ApiError> {
    load_game_for_member(conn, id, user_id)
        .await
        .map(GameResponse::from)
}

/// Essais de tirage d'un code de salle libre avant d'abandonner (16 millions de codes possibles :
/// un second essai est déjà rarissime).
const ROOM_CODE_ATTEMPTS: usize = 5;

pub async fn create(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    payload: CreateGameRequest,
) -> Result<GameResponse, ApiError> {
    if ScriptRepository::find_by_id(conn, payload.script_id.clone())
        .await?
        .is_none()
    {
        return Err(ErrorCode::ScriptNotFound.into());
    }

    let mut room_code = None;
    for _ in 0..ROOM_CODE_ATTEMPTS {
        let candidate = generate_room_code();
        if !GameRepository::room_code_taken(conn, &candidate).await? {
            room_code = Some(candidate);
            break;
        }
    }
    let room_code =
        room_code.ok_or_else(|| ApiError::internal("No free room code after several attempts"))?;

    let new_item = NewGame {
        room_code,
        storyteller_id: user_id,
        script_id: payload.script_id,
        status: GameStatus::Lobby,
        player_count: payload.player_count,
        current_round: 0,
    };
    Ok(GameResponse::from(
        GameRepository::create(conn, new_item).await?,
    ))
}

pub async fn delete(conn: &mut AsyncPgConnection, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    let item = GameRepository::find_by_id(conn, id)
        .await?
        .ok_or_else(game_not_found)?;

    if item.storyteller_id != user_id {
        return Err(
            ApiError::new(ErrorCode::Forbidden).with_detail("You can only delete your own games")
        );
    }

    GameRepository::delete(conn, id).await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Lobby
// ---------------------------------------------------------------------------

/// Rejoint une partie avec son code.
///
/// - Idempotent : un compte déjà joueur retrouve sa place, quelle que soit la phase
///   (reprise après un téléphone verrouillé ou un rechargement).
/// - Sinon : partie en `LOBBY`, non pleine, et le conteur ne peut pas être joueur de sa partie.
///
/// La partie est verrouillée pendant la transaction : deux joueurs qui rejoignent en même temps
/// la dernière place ne peuvent pas la prendre tous les deux.
pub async fn join(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    payload: JoinGameRequest,
) -> Result<JoinGameResponse, ApiError> {
    let room_code = payload.room_code.trim().to_uppercase();

    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = GameRepository::find_by_room_code_for_update(conn, &room_code)
            .await?
            .ok_or_else(|| ApiError::new(ErrorCode::RoomCodeNotFound))?;

        if game.storyteller_id == user_id {
            return Err(ApiError::new(ErrorCode::Conflict)
                .with_detail("The storyteller cannot join their own game as a player"));
        }

        if let Some(player) =
            GamePlayerRepository::find_by_game_and_user(conn, game.id, user_id).await?
        {
            return Ok(JoinGameResponse {
                player_id: player.id,
                game: GameResponse::from(game),
            });
        }

        if game.status != GameStatus::Lobby {
            return Err(ApiError::new(ErrorCode::GameAlreadyStarted));
        }
        if GameKickRepository::exists(conn, game.id, user_id).await? {
            return Err(ApiError::new(ErrorCode::RemovedFromGame));
        }

        let joined = GamePlayerRepository::count_by_game(conn, game.id).await?;
        if joined >= i64::from(game.player_count) {
            return Err(ApiError::new(ErrorCode::GameFull));
        }

        let player = GamePlayerRepository::create(
            conn,
            NewGamePlayer {
                game_id: game.id,
                user_id,
                seat_position: None,
            },
        )
        .await?;

        log_public_event(
            conn,
            &game,
            "player_joined",
            user_id,
            serde_json::json!({ "player_id": player.id }),
        )
        .await?;

        Ok(JoinGameResponse {
            player_id: player.id,
            game: GameResponse::from(game),
        })
    })
    .await
}

/// Joueurs de la partie (vue publique), réservé aux membres.
pub async fn get_players(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<Vec<PlayerResponse>, ApiError> {
    let game = load_game_for_member(conn, id, user_id).await?;
    let players = GamePlayerRepository::find_by_game_with_pseudo(conn, game.id).await?;
    Ok(players.into_iter().map(PlayerResponse::from).collect())
}

/// Un joueur quitte la partie. Avant la distribution, il disparaît de la table ; en cours de
/// partie, sa place et son rôle restent au grimoire et le conteur agit pour lui.
pub async fn leave(conn: &mut AsyncPgConnection, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_game(conn, id).await?;

        let player = match find_membership(conn, &game, user_id).await? {
            Some(Membership::Player(player)) => player,
            Some(Membership::Storyteller) => {
                return Err(ApiError::new(ErrorCode::Conflict)
                    .with_detail("The storyteller cannot leave their own game"));
            }
            None => return Err(game_not_found()),
        };

        let event = if game.status == GameStatus::Lobby {
            "player_left"
        } else {
            "player_left_table"
        };
        remove_from_table(conn, &game, &player, user_id, event).await
    })
    .await
}

/// Le conteur exclut un joueur. Avant la distribution, il disparaît de la table ; en cours de
/// partie, sa place et son rôle restent au grimoire (design/C7 23f).
pub async fn kick_player(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    player_id: Uuid,
) -> Result<(), ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        // Exclure reste possible pendant la pause (la table se gère)
        let game = lock_as_storyteller_during_pause(conn, id, user_id, "remove a player").await?;

        let player = GamePlayerRepository::find_by_id(conn, player_id)
            .await?
            .filter(|p| p.game_id == game.id && p.left_at.is_none())
            .ok_or_else(|| ApiError::new(ErrorCode::PlayerNotFound))?;

        if game.status == GameStatus::Lobby {
            // Sa ligne disparaît : sans cette trace, il pourrait rejoindre aussitôt avec le code
            GameKickRepository::record(conn, game.id, player.user_id).await?;
        } else {
            // En partie, l'exclusion garde sa place au grimoire : le conteur peut l'annuler
            take_snapshot(conn, &game, "Exclusion d'un joueur").await?;
        }
        remove_from_table(conn, &game, &player, user_id, "player_kicked").await
    })
    .await
}
