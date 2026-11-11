use chrono::NaiveDateTime;
use diesel::prelude::*;
use diesel_derive_enum::DbEnum;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::db::game::model::Game;

/// Modèle Diesel représentant une ligne de la table `game_events` : le journal de la partie.
/// `seq` est interne : ne jamais l'envoyer à un joueur (ses sauts révéleraient une activité de nuit).
#[derive(
    Debug, Clone, Serialize, Deserialize, Queryable, Selectable, Identifiable, Associations,
)]
#[diesel(table_name = crate::db::schema::game_events)]
#[diesel(check_for_backend(diesel::pg::Pg))]
#[diesel(belongs_to(Game))]
pub struct GameEvent {
    pub id: Uuid,
    pub game_id: Uuid,
    /// Numéro d'ordre croissant au sein de la partie.
    pub seq: i64,
    pub round_number: i32,
    /// Type d'événement (ex. `player_joined`, `card_picked`, `correction`).
    pub event_type: String,
    pub audience: EventAudience,
    /// Destinataire si `audience` vaut `Player`.
    pub player_id: Option<Uuid>,
    /// Compte à l'origine de l'action ; `None` pour une action du système.
    pub actor_user_id: Option<Uuid>,
    pub payload: serde_json::Value,
    /// Action annulée par le conteur.
    pub is_undone: bool,
    pub created_at: NaiveDateTime,
}

/// Modèle pour les insertions (INSERT INTO).
/// `seq` doit être calculé dans la même transaction que l'action (voir `GameEventRepository::next_seq`).
#[derive(Debug, Insertable)]
#[diesel(table_name = crate::db::schema::game_events)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct NewGameEvent {
    pub game_id: Uuid,
    pub seq: i64,
    pub round_number: i32,
    pub event_type: String,
    pub audience: EventAudience,
    pub player_id: Option<Uuid>,
    pub actor_user_id: Option<Uuid>,
    pub payload: serde_json::Value,
}

/// Destinataires d'un événement (enum PostgreSQL `event_audience`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, DbEnum, Serialize, Deserialize, ToSchema)]
#[ExistingTypePath = "crate::db::schema::sql_types::EventAudience"]
#[DbValueStyle = "SCREAMING_SNAKE_CASE"]
pub enum EventAudience {
    /// Tous les membres de la partie.
    Public,
    /// Le conteur uniquement.
    Storyteller,
    /// Un seul joueur (`player_id`).
    Player,
}
