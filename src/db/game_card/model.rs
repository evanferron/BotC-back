use chrono::NaiveDateTime;
use diesel::prelude::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::db::game::model::Game;

/// Modèle Diesel représentant une ligne de la table `game_cards` : une carte de la composition.
/// Contient le rôle réel : ne jamais l'exposer à un joueur.
#[derive(
    Debug, Clone, Serialize, Deserialize, Queryable, Selectable, Identifiable, Associations,
)]
#[diesel(table_name = crate::db::schema::game_cards)]
#[diesel(check_for_backend(diesel::pg::Pg))]
#[diesel(belongs_to(Game))]
pub struct GameCard {
    pub id: Uuid,
    pub game_id: Uuid,
    /// Rôle réel de la carte.
    pub role_id: String,
    /// Rôle vu par le joueur qui la prend (ex. l'Ivrogne). `None` = identique à `role_id`.
    pub shown_role_id: Option<String>,
    /// Position face cachée, attribuée au lancement après mélange.
    pub position: Option<i32>,
    /// Joueur qui a choisi la carte (`None` tant qu'elle est disponible).
    pub picked_by: Option<Uuid>,
    pub picked_at: Option<NaiveDateTime>,
}

/// Modèle pour les insertions (INSERT INTO), à la création ou au changement de composition.
#[derive(Debug, Insertable)]
#[diesel(table_name = crate::db::schema::game_cards)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct NewGameCard {
    pub game_id: Uuid,
    pub role_id: String,
    pub shown_role_id: Option<String>,
}

/// Modèle pour les mises à jour partielles (UPDATE).
/// Seuls les champs `Some` sont mis à jour ; `Some(None)` remet la colonne à NULL.
#[derive(Debug, Default, AsChangeset)]
#[diesel(table_name = crate::db::schema::game_cards)]
pub struct GameCardChangeset {
    pub shown_role_id: Option<Option<String>>,
    pub position: Option<Option<i32>>,
    pub picked_by: Option<Option<Uuid>>,
    pub picked_at: Option<Option<NaiveDateTime>>,
}
