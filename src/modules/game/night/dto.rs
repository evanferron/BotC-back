use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use crate::db::game::model::GameStatus;
use crate::db::night_action::model::ActionStatus;
use crate::db::player_message::model::{MessageKind, PlayerMessage};
use crate::db::role::model::ActionKind;
use crate::modules::game::dto::RoleSummary;

// ---------------------------------------------------------------------------
// Vue conteur
// ---------------------------------------------------------------------------

/// Joueur réveillé par une étape.
#[derive(Debug, Serialize, ToSchema)]
pub struct StepActor {
    pub id: Uuid,
    pub pseudo: String,
    pub is_alive: bool,
    /// Vrai si le joueur n'a pas ce rôle mais croit l'avoir (l'Ivrogne).
    pub believes_role: bool,
}

/// Une étape de nuit, vue par le conteur.
#[derive(Debug, Serialize, ToSchema)]
pub struct NightStepResponse {
    pub id: Uuid,
    pub step_order: i32,
    /// Rôle de l'étape, ou `minion_info`, `demon_info`, `custom`.
    pub action_type: String,
    pub action_kind: ActionKind,
    pub status: ActionStatus,
    pub role: Option<RoleSummary>,
    /// Consigne du script pour le conteur.
    pub reminder: Option<String>,
    /// Joueur réveillé (`None` : rôle absent ou étape sans joueur unique).
    pub actor: Option<StepActor>,
    pub target_id: Option<Uuid>,
    pub second_target_id: Option<Uuid>,
    pub target_role_id: Option<String>,
    pub storyteller_note: Option<String>,
    /// Le joueur de l'étape peut se désigner lui-même (le Moine : non), y compris quand le conteur
    /// choisit à sa place.
    pub can_choose_self: bool,
}

/// Réponse de `GET /games/{id}/night` : la nuit en cours ou la dernière nuit jouée.
#[derive(Debug, Serialize, ToSchema)]
pub struct NightResponse {
    pub round: i32,
    pub is_first_night: bool,
    pub steps: Vec<NightStepResponse>,
    /// Rôles bluff du Démon (tirés à la première nuit).
    pub demon_bluffs: Vec<RoleSummary>,
    /// Toutes les étapes sont traitées : le conteur peut lever le jour.
    pub resolved: bool,
    /// Morts calculés par la nuit automatique, à confirmer au lever du jour.
    pub proposed_deaths: Vec<Uuid>,
    /// Joueurs dont la nuit attend encore le choix.
    pub waiting_count: usize,
}

/// Choix d'un joueur, selon le gabarit de l'étape.
#[derive(Debug, Default, Clone, Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct StepChoice {
    pub target_id: Option<Uuid>,
    pub second_target_id: Option<Uuid>,
    #[validate(length(min = 1, max = 50))]
    pub target_role_id: Option<String>,
}

/// Décision du conteur sur une étape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
pub enum StepDecision {
    /// Applique le choix reçu.
    Accepted,
    /// Remplace le choix (ou choisit à la place du joueur).
    Modified,
    /// N'applique pas le choix.
    Ignored,
}

/// Corps de `POST /games/{id}/night/steps/{step_id}/resolve`.
#[derive(Debug, Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct ResolveStepRequest {
    pub decision: StepDecision,
    /// Choix final, obligatoire pour `Modified`.
    #[validate(nested)]
    pub choice: Option<StepChoice>,
    #[validate(length(max = 500))]
    pub note: Option<String>,
}

/// Corps de `POST /games/{id}/night/steps` : étape ajoutée à la fin de la nuit.
#[derive(Debug, Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct AddStepRequest {
    #[validate(length(min = 1, max = 50))]
    pub role_id: Option<String>,
    pub actor_id: Option<Uuid>,
    pub action_kind: ActionKind,
}

/// Corps de `POST /games/{id}/night/end`.
#[derive(Debug, Default, Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct EndNightRequest {
    /// Joueurs morts cette nuit, annoncés au lever du jour (liste éventuellement vide).
    #[serde(default)]
    pub deaths: Vec<Uuid>,
}

/// Réponse de `POST /games/{id}/night/end`.
#[derive(Debug, Serialize, ToSchema)]
pub struct EndNightResponse {
    /// Étapes laissées sans suite, passées automatiquement.
    pub skipped_step_ids: Vec<Uuid>,
    /// `Day`, ou `Ended` si la partie s'arrête à l'aube (Démon mort, deux vivants).
    pub game_status: GameStatus,
}

// ---------------------------------------------------------------------------
// Vue joueur
// ---------------------------------------------------------------------------

/// Demande en cours pour le joueur. Ne révèle ni le rôle ni la place de l'étape dans la nuit.
#[derive(Debug, Serialize, ToSchema)]
pub struct PromptResponse {
    pub step_id: Uuid,
    pub action_kind: ActionKind,
    /// Le joueur peut se désigner lui-même (le Moine : non) : l'écran grise sa propre ligne.
    pub can_choose_self: bool,
}

/// Réponse de `GET /games/{id}/night/prompt` : même forme pour tous les joueurs.
#[derive(Debug, Serialize, ToSchema)]
pub struct NightPromptResponse {
    pub prompt: Option<PromptResponse>,
}

// ---------------------------------------------------------------------------
// Messages du conteur
// ---------------------------------------------------------------------------

/// Corps de `POST /games/{id}/players/{player_id}/messages`.
/// Les champs à fournir dépendent de `kind` (TEAM_INFO est réservé au moteur).
#[derive(Debug, Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct SendMessageRequest {
    pub kind: MessageKind,
    #[validate(length(max = 280))]
    pub content: Option<String>,
    /// PLAYERS : joueurs montrés.
    #[serde(default)]
    pub player_ids: Vec<Uuid>,
    /// ROLES : rôles montrés.
    #[serde(default)]
    pub role_ids: Vec<String>,
    /// NUMBER : nombre montré.
    pub number: Option<i32>,
    /// YES_NO : réponse montrée.
    pub answer: Option<bool>,
    /// Étape de nuit à laquelle le message se rapporte.
    pub night_action_id: Option<Uuid>,
}

/// Message du conteur, vu par son destinataire.
#[derive(Debug, Serialize, ToSchema)]
pub struct MessageResponse {
    pub id: Uuid,
    pub round_number: i32,
    pub kind: MessageKind,
    pub content: Option<String>,
    /// Selon `kind` : `{ "player_ids": [...] }`, `{ "role_ids": [...] }`, `{ "number": 2 }`,
    /// `{ "answer": true }`, ou pour TEAM_INFO `{ "demon_ids", "minion_ids", "bluff_role_ids" }`.
    #[schema(value_type = Object)]
    pub payload: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub read_at: Option<DateTime<Utc>>,
}

impl From<PlayerMessage> for MessageResponse {
    fn from(message: PlayerMessage) -> Self {
        Self {
            id: message.id,
            round_number: message.round_number,
            kind: message.kind,
            content: message.content,
            payload: message.payload,
            created_at: message.created_at,
            read_at: message.read_at,
        }
    }
}
