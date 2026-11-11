use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use crate::db::game::model::{Game, GameStatus};
use crate::db::game_player::model::GamePlayer;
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

// ---------------------------------------------------------------------------
// Lobby
// ---------------------------------------------------------------------------

#[derive(Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct JoinGameRequest {
    /// Code de la partie donné par le conteur (casse et espaces ignorés).
    #[schema(example = "K7QM2X")]
    #[validate(length(min = 1, max = 20, message = "Room code is required"))]
    pub room_code: String,
}

/// Réponse de `POST /games/join` : la partie rejointe et la place du joueur.
#[derive(Debug, Serialize, ToSchema)]
pub struct JoinGameResponse {
    pub game: GameResponse,
    pub player_id: Uuid,
}

/// Vue publique d'un joueur : ce que tout membre de la partie peut voir.
/// Ne contient jamais le rôle ni l'alignement.
#[derive(Debug, Serialize, ToSchema)]
pub struct PlayerResponse {
    pub id: Uuid,
    pub user_id: Uuid,
    /// Pseudo du compte, affiché en partie.
    pub pseudo: String,
    /// Place autour de la table, fixée par le conteur.
    pub seat_position: Option<i32>,
    pub is_alive: bool,
    pub has_ghost_vote: bool,
    pub joined_at: NaiveDateTime,
}

impl From<(GamePlayer, String)> for PlayerResponse {
    fn from((player, pseudo): (GamePlayer, String)) -> Self {
        Self {
            id: player.id,
            user_id: player.user_id,
            pseudo,
            seat_position: player.seat_position,
            is_alive: player.is_alive,
            has_ghost_vote: player.has_ghost_vote,
            joined_at: player.joined_at,
        }
    }
}
