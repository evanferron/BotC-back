use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use crate::db::game::model::GameStatus;
use crate::db::nomination::model::{Nomination, NominationStatus};
use crate::db::role::model::Alignment;
use crate::db::vote::model::Vote;

// ---------------------------------------------------------------------------
// Path params
// ---------------------------------------------------------------------------

#[derive(Deserialize, Validate)]
pub struct NominationParams {
    pub id: Uuid,
    pub nomination_id: Uuid,
}

// ---------------------------------------------------------------------------
// Requêtes
// ---------------------------------------------------------------------------

/// Ouvre (`true`) ou ferme (`false`) le conseil.
#[derive(Debug, Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct CouncilRequest {
    pub open: bool,
}

/// Nomination saisie par le conteur, telle qu'annoncée à voix haute.
#[derive(Debug, Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct NominateRequest {
    /// Joueur nommé.
    pub nominee_id: Uuid,
    /// Joueur qui nomme.
    pub nominator_id: Uuid,
    /// Neutralise la Vierge (empoisonnée par exemple) : aucune capacité appliquée automatiquement.
    #[serde(default)]
    pub suppress_abilities: bool,
}

/// Vote d'un joueur. Définitif une fois envoyé.
#[derive(Debug, Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct VoteRequest {
    /// `true` = pour l'exécution. Un mort qui vote pour utilise son vote fantôme ;
    /// `false` lui permet de le garder.
    pub is_yes: bool,
}

/// Fin du jour décidée par le conteur.
#[derive(Debug, Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct EndDayRequest {
    /// Exécuter le joueur sur l'échafaud (vrai par défaut). `false` : le conteur passe outre.
    #[serde(default = "default_true")]
    pub execute: bool,
    /// Neutralise le Maire (empoisonné par exemple).
    #[serde(default)]
    pub suppress_abilities: bool,
}

/// Tir du Pourfendeur, annoncé à voix haute et saisi par le conteur.
#[derive(Debug, Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct SlayRequest {
    /// Joueur qui dit pourfendre (vrai Pourfendeur ou bluff).
    pub shooter_id: Uuid,
    pub target_id: Uuid,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SlayResponse {
    /// La cible meurt : le jour se termine (nuit, ou fin de partie).
    pub target_died: bool,
    pub game_status: GameStatus,
    /// Renseigné si la mort du Démon termine la partie.
    pub winner: Option<Alignment>,
}

fn default_true() -> bool {
    true
}

// ---------------------------------------------------------------------------
// Réponses
// ---------------------------------------------------------------------------

/// Vote public d'un joueur : à la table, les mains se lèvent.
#[derive(Debug, Serialize, ToSchema)]
pub struct VoteResponse {
    pub voter_id: Uuid,
    pub is_yes: bool,
    pub used_ghost_vote: bool,
}

impl From<&Vote> for VoteResponse {
    fn from(vote: &Vote) -> Self {
        Self {
            voter_id: vote.voter_id,
            is_yes: vote.is_yes,
            used_ghost_vote: vote.used_ghost_vote,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct NominationResponse {
    pub id: Uuid,
    pub nominee_id: Uuid,
    pub nominator_id: Option<Uuid>,
    pub status: NominationStatus,
    /// Voix pour, en direct pendant le vote, définitives à la clôture.
    pub yes_count: i32,
    pub no_count: i32,
    pub votes: Vec<VoteResponse>,
    /// Le joueur nommé a été exécuté à la fin du jour.
    pub executed: bool,
}

impl NominationResponse {
    pub fn new(nomination: &Nomination, votes: &[Vote]) -> Self {
        let yes = votes.iter().filter(|v| v.is_yes).count() as i32;
        Self {
            id: nomination.id,
            nominee_id: nomination.nominee_id,
            nominator_id: nomination.nominator_id,
            status: nomination.status,
            yes_count: nomination.yes_count.unwrap_or(yes),
            no_count: votes.len() as i32 - yes,
            votes: votes.iter().map(VoteResponse::from).collect(),
            executed: nomination.executed == Some(true),
        }
    }
}

/// État du jour, identique pour tous les membres : tout y est public.
#[derive(Debug, Serialize, ToSchema)]
pub struct DayResponse {
    pub round: i32,
    pub status: GameStatus,
    /// Vivants encore à table : base du seuil (un joueur parti ne vote plus).
    pub alive_count: i32,
    /// Voix pour nécessaires pour monter sur l'échafaud : la moitié de `alive_count`, arrondie
    /// au-dessus.
    pub threshold: i32,
    /// Joueurs qui peuvent encore voter, encore à table : vivants, et morts avec leur vote fantôme.
    pub eligible_voter_ids: Vec<Uuid>,
    /// Nominations du jour, dans l'ordre (les annulées sont exclues).
    pub nominations: Vec<NominationResponse>,
    /// Joueur qui serait exécuté si le jour finissait maintenant.
    pub on_the_block: Option<Uuid>,
}

/// Capacité appliquée automatiquement à une nomination.
#[derive(Debug, Serialize, ToSchema)]
pub struct VirginOutcome {
    /// Joueur exécuté sur-le-champ (celui qui a nommé la Vierge).
    pub executed_player_id: Uuid,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct NominateResponse {
    pub nomination: NominationResponse,
    /// Renseigné si la Vierge s'est déclenchée : le jour est fini, la nuit commence.
    pub virgin: Option<VirginOutcome>,
    pub game_status: GameStatus,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EndDayResponse {
    pub executed_player_id: Option<Uuid>,
    pub game_status: GameStatus,
    /// Renseigné si la partie se termine (Maire, Saint, Démon exécuté, deux vivants).
    pub winner: Option<Alignment>,
}
