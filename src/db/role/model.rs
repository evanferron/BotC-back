use diesel::prelude::*;
use diesel_derive_enum::DbEnum;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::db::script::model::Script;

/// Modèle Diesel représentant une ligne de la table `roles`.
/// L'id est un identifiant lisible (slug), ex. `washerwoman`.
#[derive(Debug, Clone, Queryable, Selectable, Identifiable, Associations)]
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
    /// Ordre de réveil la première nuit (`None` = ne se réveille pas).
    pub first_night_order: Option<i32>,
    /// Ordre de réveil les nuits suivantes (`None` = ne se réveille pas).
    pub other_night_order: Option<i32>,
    pub first_night_action: ActionKind,
    pub other_night_action: ActionKind,
    pub day_action: ActionKind,
    /// Consigne affichée au conteur la première nuit.
    pub first_night_reminder: Option<String>,
    /// Consigne affichée au conteur les nuits suivantes.
    pub other_night_reminder: Option<String>,
    /// Le joueur peut se désigner lui-même dans ses choix de nuit (le Moine : non).
    pub can_choose_self: bool,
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
    pub first_night_order: Option<i32>,
    pub other_night_order: Option<i32>,
    pub first_night_action: ActionKind,
    pub other_night_action: ActionKind,
    pub day_action: ActionKind,
    pub first_night_reminder: Option<String>,
    pub other_night_reminder: Option<String>,
    pub can_choose_self: bool,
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

/// Alignement (enum PostgreSQL `alignment`), partagé avec `game_players` et `games.winner`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, DbEnum, Serialize, Deserialize, ToSchema)]
#[ExistingTypePath = "crate::db::schema::sql_types::Alignment"]
#[DbValueStyle = "SCREAMING_SNAKE_CASE"]
pub enum Alignment {
    Good,
    Evil,
}

/// Gabarit d'action d'un rôle, qui détermine l'écran affiché au joueur
/// (enum PostgreSQL `action_kind`, partagé avec `night_actions`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, DbEnum, Serialize, Deserialize, ToSchema)]
#[ExistingTypePath = "crate::db::schema::sql_types::ActionKind"]
#[DbValueStyle = "SCREAMING_SNAKE_CASE"]
pub enum ActionKind {
    /// Le rôle n'agit pas à ce moment-là.
    None,
    /// Le joueur choisit un joueur.
    ChooseOnePlayer,
    /// Le joueur choisit deux joueurs.
    ChooseTwoPlayers,
    /// Le joueur choisit un rôle.
    ChooseRole,
    /// Simple confirmation : le joueur reçoit une information du conteur.
    Confirm,
}
