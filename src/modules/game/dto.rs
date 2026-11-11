use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use crate::db::game::model::{Game, GameStatus};
use crate::db::role::model::Alignment;

#[derive(Debug, Serialize, ToSchema)]
pub struct GameResponse {
    pub id: Uuid,
    pub room_code: String,
    pub storyteller_id: Uuid,
    pub script_id: String,
    pub status: GameStatus,
    pub player_count: i32,
    pub current_round: i32,
    pub winner: Option<Alignment>,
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
            player_count: item.player_count,
            current_round: item.current_round,
            winner: item.winner,
            created_at: item.created_at,
            updated_at: item.updated_at,
        }
    }
}

#[derive(Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct CreateGameRequest {
    #[schema(example = "trouble_brewing")]
    #[validate(length(min = 1, max = 50))]
    pub script_id: String,

    /// Nombre de joueurs prévu (hors conteur).
    #[schema(example = 7)]
    #[validate(range(min = 5, max = 15, message = "Player count must be between 5 and 15"))]
    pub player_count: i32,
}

#[derive(Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct UpdateGameRequest {
    pub status: Option<GameStatus>,
}
