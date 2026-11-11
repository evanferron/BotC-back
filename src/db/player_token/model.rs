use diesel::prelude::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::db::game::model::Game;

/// Modèle Diesel représentant une ligne de la table `player_tokens`
/// (marqueur posé par le conteur sur un joueur).
#[derive(
    Debug, Clone, Serialize, Deserialize, Queryable, Selectable, Identifiable, Associations,
)]
#[diesel(table_name = crate::db::schema::player_tokens)]
#[diesel(check_for_backend(diesel::pg::Pg))]
#[diesel(belongs_to(Game))]
pub struct PlayerToken {
    pub id: Uuid,
    pub game_id: Uuid,
    pub target_player_id: Uuid,
    pub token_name: String,
    pub is_active: bool,
}

/// Modèle pour les insertions (INSERT INTO). `is_active` vaut `TRUE` par défaut en DB.
#[derive(Debug, Insertable)]
#[diesel(table_name = crate::db::schema::player_tokens)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct NewPlayerToken {
    pub game_id: Uuid,
    pub target_player_id: Uuid,
    pub token_name: String,
}

/// Modèle pour les mises à jour partielles (UPDATE).
#[derive(Debug, Default, AsChangeset)]
#[diesel(table_name = crate::db::schema::player_tokens)]
pub struct PlayerTokenChangeset {
    pub is_active: Option<bool>,
}
