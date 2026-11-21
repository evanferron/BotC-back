use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use validator::Validate;

use crate::db::role::model::{Alignment, CharacterType, Role};
use crate::db::script::model::Script;

// ---------------------------------------------------------------------------
// Path params
// ---------------------------------------------------------------------------

/// Identifiant lisible d'un script (slug), ex. `trouble_brewing`.
#[derive(Deserialize, Validate)]
pub struct ScriptIdParams {
    #[validate(length(min = 1, max = 50))]
    pub id: String,
}

// ---------------------------------------------------------------------------
// Response
// ---------------------------------------------------------------------------

/// Script tel qu'il apparaît dans le catalogue.
#[derive(Debug, Serialize, ToSchema)]
pub struct ScriptResponse {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
}

impl From<Script> for ScriptResponse {
    fn from(script: Script) -> Self {
        Self {
            id: script.id,
            name: script.name,
            description: script.description,
        }
    }
}

/// Rôle d'un script, partie publique uniquement : ni ordre de nuit, ni consignes au conteur.
#[derive(Debug, Serialize, ToSchema)]
pub struct ScriptRoleResponse {
    pub id: String,
    pub name: String,
    pub character_type: CharacterType,
    /// Équipe de départ du rôle (un Étranger est dans la bonne équipe).
    pub default_alignment: Alignment,
    pub ability_description: Option<String>,
}

impl From<Role> for ScriptRoleResponse {
    fn from(role: Role) -> Self {
        Self {
            id: role.id,
            name: role.name,
            character_type: role.character_type,
            default_alignment: role.default_alignment,
            ability_description: role.ability_description,
        }
    }
}

/// Script avec l'ensemble de ses rôles.
#[derive(Debug, Serialize, ToSchema)]
pub struct ScriptDetailResponse {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub roles: Vec<ScriptRoleResponse>,
}
