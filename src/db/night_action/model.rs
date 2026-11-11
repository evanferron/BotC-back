use chrono::NaiveDateTime;
use diesel::prelude::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::db::game::model::Game;

/// Modèle Diesel représentant une ligne de la table `night_actions`.
/// `actor_id` et `target_id` référencent tous deux `game_players`.
#[derive(
    Debug, Clone, Serialize, Deserialize, Queryable, Selectable, Identifiable, Associations,
)]
#[diesel(table_name = crate::db::schema::night_actions)]
#[diesel(check_for_backend(diesel::pg::Pg))]
#[diesel(belongs_to(Game))]
pub struct NightAction {
    pub id: Uuid,
    pub game_id: Uuid,
    pub actor_id: Uuid,
    pub target_id: Option<Uuid>,
    pub round_number: i32,
    pub action_type: String,
    pub created_at: NaiveDateTime,
}

/// Modèle pour les insertions (INSERT INTO). `created_at` est géré par la DB.
#[derive(Debug, Insertable)]
#[diesel(table_name = crate::db::schema::night_actions)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct NewNightAction {
    pub game_id: Uuid,
    pub actor_id: Uuid,
    pub target_id: Option<Uuid>,
    pub round_number: i32,
    pub action_type: String,
}
