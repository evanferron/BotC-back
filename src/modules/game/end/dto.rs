use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use crate::db::game::model::GameStatus;
use crate::db::role::model::Alignment;
use crate::modules::game::dto::RoleSummary;

/// Déclaration de fin par le conteur. Sur une partie déjà terminée, corrige le camp ou la raison.
#[derive(Debug, Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct EndGameRequest {
    pub winner: Alignment,
    /// Raison annoncée (ex. « Le Démon a été exécuté »).
    #[validate(length(max = 200, message = "Reason must be at most 200 characters"))]
    pub reason: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EndGameResponse {
    pub game_status: GameStatus,
    pub winner: Alignment,
    pub reason: Option<String>,
}

/// Joueur révélé à la fin : tout est public.
#[derive(Debug, Serialize, ToSchema)]
pub struct RevealedPlayer {
    pub id: Uuid,
    pub pseudo: String,
    pub seat_position: Option<i32>,
    pub is_alive: bool,
    /// Rôle réel en fin de partie.
    pub role: Option<RoleSummary>,
    /// Rôle que le joueur croyait avoir, s'il différait (l'Ivrogne).
    pub shown_role: Option<RoleSummary>,
    pub alignment: Option<Alignment>,
}

/// Récapitulatif d'une partie terminée, identique pour tous les membres.
#[derive(Debug, Serialize, ToSchema)]
pub struct SummaryResponse {
    pub winner: Option<Alignment>,
    pub reason: Option<String>,
    pub rounds: i32,
    pub players: Vec<RevealedPlayer>,
}
