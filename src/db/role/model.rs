use diesel::prelude::*;
use diesel_derive_enum::DbEnum;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::db::script::model::Script;

/// Modèle Diesel représentant une ligne de la table `roles`.
/// L'id est un identifiant lisible (slug), ex. `washerwoman`.
#[derive(
    Debug, Clone, Serialize, Deserialize, Queryable, Selectable, Identifiable, Associations,
)]
#[diesel(table_name = crate::db::schema::roles)]
#[diesel(check_for_backend(diesel::pg::Pg))]
#[diesel(belongs_to(Script))]
pub struct Role {
    pub id: String,
    pub script_id: Option<String>,
    pub name: String,
    pub character_type: CharacterType,
    pub default_alignment: Alignment,
    pub ability_description: Option<String>,
}

/// Modèle pour les insertions (INSERT INTO).
#[derive(Debug, Insertable)]
#[diesel(table_name = crate::db::schema::roles)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct NewRole {
    pub id: String,
    pub script_id: Option<String>,
    pub name: String,
    pub character_type: CharacterType,
    pub default_alignment: Alignment,
    pub ability_description: Option<String>,
}

/// Type de personnage (enum PostgreSQL `character_type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, DbEnum, Serialize, Deserialize, ToSchema)]
#[ExistingTypePath = "crate::db::schema::sql_types::CharacterType"]
#[DbValueStyle = "SCREAMING_SNAKE_CASE"]
pub enum CharacterType {
    Townsfolk,
    Outsider,
    Minion,
    Demon,
}

/// Alignement (enum PostgreSQL `alignment`), partagé avec `game_players`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, DbEnum, Serialize, Deserialize, ToSchema)]
#[ExistingTypePath = "crate::db::schema::sql_types::Alignment"]
#[DbValueStyle = "SCREAMING_SNAKE_CASE"]
pub enum Alignment {
    Good,
    Evil,
}
