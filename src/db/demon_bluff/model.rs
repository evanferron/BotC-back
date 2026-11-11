use diesel::prelude::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::db::game::model::Game;
use crate::db::role::model::Role;

/// Modèle Diesel représentant une ligne de la table `demon_bluffs`
/// (rôle non distribué montré au démon). Information réservée au démon et au conteur.
#[derive(
    Debug, Clone, Serialize, Deserialize, Queryable, Selectable, Identifiable, Associations,
)]
#[diesel(table_name = crate::db::schema::demon_bluffs)]
#[diesel(check_for_backend(diesel::pg::Pg))]
#[diesel(belongs_to(Game))]
#[diesel(belongs_to(Role))]
pub struct DemonBluff {
    pub id: Uuid,
    pub game_id: Uuid,
    pub role_id: String,
}

/// Modèle pour les insertions (INSERT INTO).
#[derive(Debug, Insertable)]
#[diesel(table_name = crate::db::schema::demon_bluffs)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct NewDemonBluff {
    pub game_id: Uuid,
    pub role_id: String,
}
