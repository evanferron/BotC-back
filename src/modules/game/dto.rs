use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use crate::db::game::model::{Game, GameStatus};

// ---------------------------------------------------------------------------
// Response
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize, ToSchema)]
pub struct GameResponse {
    pub id: Uuid,
    pub room_code: String,
    pub storyteller_id: Uuid,
    pub script_id: Option<String>,
    pub status: GameStatus,
    pub current_round: i32,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

impl From<Game> for GameResponse {
    fn from(item: Game) -> Self {
        Self {
            id: item.id,
            room_code: item.room_code,
            storyteller_id: item.storyteller_id,
            script_id: item.script_id,
            status: item.status,
            current_round: item.current_round,
            created_at: item.created_at,
            updated_at: item.updated_at,
        }
    }
}

// ---------------------------------------------------------------------------
// Create
// ---------------------------------------------------------------------------

#[derive(Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct CreateGameRequest {
    #[validate(length(min = 1, max = 50))]
    pub script_id: Option<String>,
}

// ---------------------------------------------------------------------------
// Update
// ---------------------------------------------------------------------------

#[derive(Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct UpdateGameRequest {
    pub status: Option<GameStatus>,
}
