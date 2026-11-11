use diesel_async::{AsyncConnection, AsyncPgConnection};
use uuid::Uuid;

use crate::core::errors::ApiError;
use crate::core::repository::PaginationParams;
use crate::db::game::model::{Game, GameChangeset, GameStatus, NewGame};
use crate::db::game::repository::GameRepository;
use crate::db::game_event::model::{EventAudience, NewGameEvent};
use crate::db::game_event::repository::GameEventRepository;
use crate::db::game_player::model::{GamePlayer, NewGamePlayer};
use crate::db::game_player::repository::GamePlayerRepository;
use crate::modules::game::dto::{
    CreateGameRequest, GameResponse, JoinGameRequest, JoinGameResponse, PlayerResponse,
    UpdateGameRequest,
};

/// Génère un code de salle de 6 caractères hexadécimaux en majuscules.
fn generate_room_code() -> String {
    Uuid::new_v4().simple().to_string()[..6].to_uppercase()
}

/// Même message pour une partie inexistante et une partie dont on n'est pas membre :
/// un non-membre ne doit pas pouvoir deviner qu'une partie existe.
fn game_not_found(id: Uuid) -> ApiError {
    ApiError::NotFound(format!("Game '{}' not found", id))
}

// ---------------------------------------------------------------------------
// Appartenance à une partie
// ---------------------------------------------------------------------------

/// Place d'un compte dans une partie.
enum Membership {
    Storyteller,
    Player(GamePlayer),
}

/// Retrouve la place du compte dans la partie, ou `None` s'il n'en est pas membre.
async fn find_membership(
    conn: &mut AsyncPgConnection,
    game: &Game,
    user_id: Uuid,
) -> Result<Option<Membership>, ApiError> {
    if game.storyteller_id == user_id {
        return Ok(Some(Membership::Storyteller));
    }
    Ok(
        GamePlayerRepository::find_by_game_and_user(conn, game.id, user_id)
            .await?
            .map(Membership::Player),
    )
}

/// Charge une partie dont le compte est membre (conteur ou joueur), sinon `NotFound`.
async fn load_game_for_member(
    conn: &mut AsyncPgConnection,
    id: Uuid,
    user_id: Uuid,
) -> Result<Game, ApiError> {
    let game = GameRepository::find_by_id(conn, id)
        .await?
        .ok_or_else(|| game_not_found(id))?;
    match find_membership(conn, &game, user_id).await? {
        Some(_) => Ok(game),
        None => Err(game_not_found(id)),
    }
}

// ---------------------------------------------------------------------------
// Journal
// ---------------------------------------------------------------------------

/// Ajoute un événement public au journal de la partie.
/// À appeler dans la transaction de l'action, après le verrou sur la partie.
async fn log_public_event(
    conn: &mut AsyncPgConnection,
    game: &Game,
    event_type: &str,
    actor_user_id: Uuid,
    payload: serde_json::Value,
) -> Result<(), ApiError> {
    let seq = GameEventRepository::next_seq(conn, game.id).await?;
    GameEventRepository::create(
        conn,
        NewGameEvent {
            game_id: game.id,
            seq,
            round_number: game.current_round,
            event_type: event_type.to_string(),
            audience: EventAudience::Public,
            player_id: None,
            actor_user_id: Some(actor_user_id),
            payload,
        },
    )
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// CRUD
// ---------------------------------------------------------------------------

/// Parties dont le compte est membre (conteur ou joueur), les plus récentes d'abord.
pub async fn get_all_by_user(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    params: PaginationParams,
) -> Result<Vec<GameResponse>, ApiError> {
    let items = GameRepository::find_paginated_by_user(conn, user_id, params).await?;
    Ok(items.into_iter().map(GameResponse::from).collect())
}

/// Partie réservée à ses membres : `NotFound` pour les autres.
pub async fn get_by_id(
    conn: &mut AsyncPgConnection,
    id: Uuid,
    user_id: Uuid,
) -> Result<GameResponse, ApiError> {
    load_game_for_member(conn, id, user_id)
        .await
        .map(GameResponse::from)
}

pub async fn create(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    payload: CreateGameRequest,
) -> Result<GameResponse, ApiError> {
    let new_item = NewGame {
        room_code: generate_room_code(),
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

pub async fn update(
    conn: &mut AsyncPgConnection,
    id: Uuid,
    user_id: Uuid,
    payload: UpdateGameRequest,
) -> Result<GameResponse, ApiError> {
    let item = GameRepository::find_by_id(conn, id)
        .await?
        .ok_or_else(|| game_not_found(id))?;

    if item.storyteller_id != user_id {
        return Err(ApiError::Authorization(
            "You can only update your own games".to_string(),
        ));
    }

    // Diesel refuse un UPDATE sans aucun champ à modifier.
    if payload.status.is_none() {
        return Ok(GameResponse::from(item));
    }

    let changeset = GameChangeset {
        status: payload.status,
        ..Default::default()
    };
    Ok(GameResponse::from(
        GameRepository::update(conn, id, changeset).await?,
    ))
}

pub async fn delete(conn: &mut AsyncPgConnection, id: Uuid, user_id: Uuid) -> Result<(), ApiError> {
    let item = GameRepository::find_by_id(conn, id)
        .await?
        .ok_or_else(|| game_not_found(id))?;

    if item.storyteller_id != user_id {
        return Err(ApiError::Authorization(
            "You can only delete your own games".to_string(),
        ));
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
            .ok_or_else(|| ApiError::NotFound("No game with this room code".to_string()))?;

        if game.storyteller_id == user_id {
            return Err(ApiError::Conflict(
                "The storyteller cannot join their own game as a player".to_string(),
            ));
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
            return Err(ApiError::Conflict(
                "The game has already started".to_string(),
            ));
        }

        let joined = GamePlayerRepository::count_by_game(conn, game.id).await?;
        if joined >= i64::from(game.player_count) {
            return Err(ApiError::Conflict("The game is full".to_string()));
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
    id: Uuid,
    user_id: Uuid,
) -> Result<Vec<PlayerResponse>, ApiError> {
    let game = load_game_for_member(conn, id, user_id).await?;
    let players = GamePlayerRepository::find_by_game_with_pseudo(conn, game.id).await?;
    Ok(players.into_iter().map(PlayerResponse::from).collect())
}

/// Un joueur quitte la partie, seulement pendant le `LOBBY`.
pub async fn leave(conn: &mut AsyncPgConnection, id: Uuid, user_id: Uuid) -> Result<(), ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = GameRepository::find_by_id_for_update(conn, id)
            .await?
            .ok_or_else(|| game_not_found(id))?;

        let player = match find_membership(conn, &game, user_id).await? {
            Some(Membership::Player(player)) => player,
            Some(Membership::Storyteller) => {
                return Err(ApiError::Conflict(
                    "The storyteller cannot leave their own game".to_string(),
                ));
            }
            None => return Err(game_not_found(id)),
        };

        if game.status != GameStatus::Lobby {
            return Err(ApiError::Conflict(
                "Players can only leave before the game starts".to_string(),
            ));
        }

        GamePlayerRepository::delete(conn, player.id).await?;
        log_public_event(
            conn,
            &game,
            "player_left",
            user_id,
            serde_json::json!({ "player_id": player.id }),
        )
        .await
    })
    .await
}

/// Le conteur exclut un joueur, seulement pendant le `LOBBY`.
pub async fn kick_player(
    conn: &mut AsyncPgConnection,
    id: Uuid,
    player_id: Uuid,
    user_id: Uuid,
) -> Result<(), ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = GameRepository::find_by_id_for_update(conn, id)
            .await?
            .ok_or_else(|| game_not_found(id))?;

        match find_membership(conn, &game, user_id).await? {
            Some(Membership::Storyteller) => {}
            Some(Membership::Player(_)) => {
                return Err(ApiError::Authorization(
                    "Only the storyteller can remove a player".to_string(),
                ));
            }
            None => return Err(game_not_found(id)),
        }

        if game.status != GameStatus::Lobby {
            return Err(ApiError::Conflict(
                "Players can only be removed before the game starts".to_string(),
            ));
        }

        let player = GamePlayerRepository::find_by_id(conn, player_id)
            .await?
            .filter(|p| p.game_id == game.id)
            .ok_or_else(|| {
                ApiError::NotFound(format!("Player '{}' not found in this game", player_id))
            })?;

        GamePlayerRepository::delete(conn, player.id).await?;
        log_public_event(
            conn,
            &game,
            "player_kicked",
            user_id,
            serde_json::json!({ "player_id": player.id }),
        )
        .await
    })
    .await
}
