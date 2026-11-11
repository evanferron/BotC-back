use diesel_async::AsyncPgConnection;
use uuid::Uuid;

use crate::core::errors::ApiError;
use crate::core::repository::PaginationParams;
use crate::db::game::model::{GameChangeset, GameStatus, NewGame};
use crate::db::game::repository::GameRepository;
use crate::modules::game::dto::{CreateGameRequest, GameResponse, UpdateGameRequest};

/// Génère un code de salle de 6 caractères hexadécimaux en majuscules.
fn generate_room_code() -> String {
    Uuid::new_v4().simple().to_string()[..6].to_uppercase()
}

pub async fn get_all_by_user(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    params: PaginationParams,
) -> Result<Vec<GameResponse>, ApiError> {
    let items = GameRepository::find_paginated_by_user(conn, user_id, params).await?;
    Ok(items.into_iter().map(GameResponse::from).collect())
}

pub async fn get_by_id(conn: &mut AsyncPgConnection, id: Uuid) -> Result<GameResponse, ApiError> {
    GameRepository::find_by_id(conn, id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Game '{}' not found", id)))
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
        .ok_or_else(|| ApiError::NotFound(format!("Game '{}' not found", id)))?;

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
        .ok_or_else(|| ApiError::NotFound(format!("Game '{}' not found", id)))?;

    if item.storyteller_id != user_id {
        return Err(ApiError::Authorization(
            "You can only delete your own games".to_string(),
        ));
    }

    GameRepository::delete(conn, id).await?;
    Ok(())
}
