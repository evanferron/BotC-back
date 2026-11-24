//! Messages échangés sur le WebSocket (JSON, champ `type` en snake_case).

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::common::error::ErrorCode;

/// Messages du client.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    /// Premier message, obligatoire : le token d'accès (jamais dans l'URL, qui finit dans les
    /// logs) et la partie à suivre. À renvoyer à chaque reconnexion.
    Hello { token: String, game_id: Uuid },
}

/// Messages du serveur.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    /// Abonnement accepté : le client peut recharger la partie pour rattraper ce qu'il a manqué.
    Subscribed { game_id: Uuid },
    /// La partie a changé : recharger ce qui est affiché.
    GameChanged { game_id: Uuid },
    /// Refus (token expiré ou invalide, partie inconnue…) ; le serveur ferme ensuite la connexion.
    Error { code: ErrorCode },
}
