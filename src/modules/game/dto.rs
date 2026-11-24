use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use crate::db::game::model::{Game, GameStatus};
use crate::db::game_player::model::GamePlayer;
use crate::db::role::model::{Alignment, CharacterType, Role};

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
    /// Raison de la fin, annoncée avec le camp vainqueur.
    pub end_reason: Option<String>,
    /// Mise en pause par le conteur : rien n'avance jusqu'à la reprise.
    pub paused: bool,
    /// Le conteur a un écran ouvert sur la partie (connexion temps réel). Renseigné seulement par
    /// `GET /games/{id}`, `false` ailleurs.
    pub storyteller_online: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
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
            end_reason: item.end_reason,
            paused: item.paused_at.is_some(),
            storyteller_online: false,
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
    /// Parti en cours de partie : sa place reste, le conteur agit pour lui.
    pub has_left: bool,
    /// A un écran ouvert sur la partie (connexion temps réel).
    pub is_online: bool,
    pub joined_at: DateTime<Utc>,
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
            has_left: player.left_at.is_some(),
            is_online: false,
            joined_at: player.joined_at,
        }
    }
}

// ---------------------------------------------------------------------------
// Distribution
// ---------------------------------------------------------------------------

/// Résumé d'un rôle, tel qu'un joueur peut le voir.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RoleSummary {
    pub id: String,
    pub name: String,
    pub character_type: CharacterType,
    pub ability_description: Option<String>,
}

impl From<&Role> for RoleSummary {
    fn from(role: &Role) -> Self {
        Self {
            id: role.id.clone(),
            name: role.name.clone(),
            character_type: role.character_type,
            ability_description: role.ability_description.clone(),
        }
    }
}

/// Une carte face cachée. `role` et `shown_role` ne sont remplis que pour le conteur.
#[derive(Debug, Serialize, ToSchema)]
pub struct CardResponse {
    pub position: i32,
    /// Joueur qui a pris la carte (`None` tant qu'elle est libre).
    pub picked_by: Option<Uuid>,
    /// Rôle réel (conteur uniquement).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<RoleSummary>,
    /// Rôle vu par le joueur s'il diffère du rôle réel (conteur uniquement).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown_role: Option<RoleSummary>,
}

/// État de la distribution, selon le lecteur.
#[derive(Debug, Serialize, ToSchema)]
pub struct DistributionResponse {
    pub cards: Vec<CardResponse>,
    /// Joueur dont c'est le tour (`None` quand toutes les cartes sont prises).
    pub current_picker_id: Option<Uuid>,
    /// Rôle du joueur qui lit, tel qu'il le voit (`None` pour le conteur ou avant d'avoir pioché).
    pub my_role: Option<RoleSummary>,
}

/// Corps de `POST /games/{id}/cards/{position}/pick`.
/// Le conteur peut choisir à la place du joueur dont c'est le tour en donnant son `player_id`.
#[derive(Debug, Default, Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct PickCardRequest {
    pub player_id: Option<Uuid>,
}

/// Réponse d'un choix de carte : uniquement le rôle affiché, jamais le rôle réel.
#[derive(Debug, Serialize, ToSchema)]
pub struct PickCardResponse {
    pub position: i32,
    pub player_id: Uuid,
    pub role: RoleSummary,
    /// Statut de la partie après le choix (`FirstNight` après la dernière carte).
    pub game_status: GameStatus,
}
