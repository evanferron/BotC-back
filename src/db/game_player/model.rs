use chrono::NaiveDateTime;
use diesel::prelude::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::db::game::model::Game;
use crate::db::role::model::Alignment;

/// Modèle Diesel représentant une ligne de la table `game_players`.
/// `user_id` vaut `None` pour un joueur invité.
/// Contient des informations secrètes (rôle, alignement) : ne jamais l'exposer tel quel à un autre joueur.
#[derive(
    Debug, Clone, Serialize, Deserialize, Queryable, Selectable, Identifiable, Associations,
)]
#[diesel(table_name = crate::db::schema::game_players)]
#[diesel(check_for_backend(diesel::pg::Pg))]
#[diesel(belongs_to(Game))]
pub struct GamePlayer {
    pub id: Uuid,
    pub game_id: Uuid,
    pub user_id: Option<Uuid>,
    pub role_id: Option<String>,
    pub current_alignment: Option<Alignment>,
    pub is_alive: bool,
    pub has_ghost_vote: bool,
    pub seat_position: Option<i32>,
    pub joined_at: NaiveDateTime,
}

/// Modèle pour les insertions (INSERT INTO).
/// `is_alive`, `has_ghost_vote` et `joined_at` ont des valeurs par défaut en DB.
#[derive(Debug, Insertable)]
#[diesel(table_name = crate::db::schema::game_players)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct NewGamePlayer {
    pub game_id: Uuid,
    pub user_id: Option<Uuid>,
    pub seat_position: Option<i32>,
}

/// Modèle pour les mises à jour partielles (UPDATE).
/// Seuls les champs `Some` sont mis à jour.
#[derive(Debug, Default, AsChangeset)]
#[diesel(table_name = crate::db::schema::game_players)]
pub struct GamePlayerChangeset {
    pub role_id: Option<String>,
    pub current_alignment: Option<Alignment>,
    pub is_alive: Option<bool>,
    pub has_ghost_vote: Option<bool>,
    pub seat_position: Option<i32>,
}
