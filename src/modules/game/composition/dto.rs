use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use validator::Validate;

use crate::db::composition_template::model::CompositionTemplate;

/// Carte d'une composition, côté conteur.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct CompositionCard {
    /// Rôle réel.
    #[validate(length(min = 1, max = 64))]
    pub role_id: String,
    /// Rôle que le joueur croira avoir (l'Ivrogne). Absent pour l'Ivrogne : tiré parmi les
    /// Villageois absents de la partie.
    #[serde(default)]
    pub shown_role_id: Option<String>,
}

/// Composition choisie par le conteur. Une liste vide revient au tirage au hasard au lancement.
#[derive(Debug, Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct SetCompositionRequest {
    #[validate(length(max = 30), nested)]
    pub cards: Vec<CompositionCard>,
}

/// Répartition des types de personnage conseillée pour le nombre de joueurs.
#[derive(Debug, Serialize, ToSchema)]
pub struct CompositionBreakdown {
    pub townsfolk: i32,
    pub outsiders: i32,
    pub minions: i32,
    pub demons: i32,
}

impl From<CompositionTemplate> for CompositionBreakdown {
    fn from(t: CompositionTemplate) -> Self {
        Self {
            townsfolk: t.townsfolk,
            outsiders: t.outsiders,
            minions: t.minions,
            demons: t.demons,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CompositionResponse {
    /// Vrai si aucune composition n'est choisie : elle sera tirée au lancement.
    pub random: bool,
    pub cards: Vec<CompositionCard>,
    /// Répartition conseillée (sans l'effet du Baron, appliqué par le client).
    pub recommended: Option<CompositionBreakdown>,
}

/// Composition conseillée, construite pour le nombre de joueurs de la partie.
#[derive(Debug, Serialize, ToSchema)]
pub struct CompositionSuggestion {
    pub id: String,
    pub name: String,
    pub description: String,
    pub cards: Vec<CompositionCard>,
}

/// Composition proposée (tirage ou suggestion), pas encore enregistrée.
#[derive(Debug, Serialize, ToSchema)]
pub struct DrawnCompositionResponse {
    pub cards: Vec<CompositionCard>,
}
