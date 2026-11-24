use chrono::{DateTime, Utc};
use diesel::prelude::*;
use uuid::Uuid;

use crate::db::game::model::Game;
use crate::db::role::model::Alignment;

/// Modèle Diesel représentant une ligne de la table `game_players`.
/// Tout joueur a un compte : `user_id` est obligatoire.
/// Contient des informations secrètes (rôle, alignement) : ne jamais l'exposer tel quel à un autre joueur.
#[derive(Debug, Clone, Queryable, Selectable, Identifiable, Associations)]
#[diesel(table_name = crate::db::schema::game_players)]
#[diesel(check_for_backend(diesel::pg::Pg))]
#[diesel(belongs_to(Game))]
pub struct GamePlayer {
    pub id: Uuid,
    pub game_id: Uuid,
    pub user_id: Uuid,
    /// Rôle réel (connu du conteur uniquement).
    pub role_id: Option<String>,
    /// Rôle affiché au joueur s'il diffère du rôle réel (ex. l'Ivrogne). `None` = identique à `role_id`.
    pub shown_role_id: Option<String>,
    pub current_alignment: Option<Alignment>,
    pub is_alive: bool,
    pub has_ghost_vote: bool,
    pub seat_position: Option<i32>,
    /// Ordre de passage pour choisir une carte.
    pub pick_order: Option<i32>,
    pub joined_at: DateTime<Utc>,
    /// Rôle sous lequel le joueur est perçu par les capacités (Espion, Reclus). `None` = rôle réel.
    pub registered_role_id: Option<String>,
    /// Note privée du conteur.
    pub storyteller_note: Option<String>,
    /// Parti en cours de partie (exclu ou devenu conteur) : sa place et son rôle restent, il n'a plus
    /// accès à la partie.
    pub left_at: Option<DateTime<Utc>>,
}

/// Modèle pour les insertions (INSERT INTO).
/// `is_alive`, `has_ghost_vote` et `joined_at` ont des valeurs par défaut en DB.
#[derive(Debug, Insertable)]
#[diesel(table_name = crate::db::schema::game_players)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct NewGamePlayer {
    pub game_id: Uuid,
    pub user_id: Uuid,
    pub seat_position: Option<i32>,
}

/// Modèle pour les mises à jour partielles (UPDATE).
/// Seuls les champs `Some` sont mis à jour ; `Some(None)` remet la colonne à NULL.
#[derive(Debug, Default, AsChangeset)]
#[diesel(table_name = crate::db::schema::game_players)]
pub struct GamePlayerChangeset {
    pub role_id: Option<Option<String>>,
    pub shown_role_id: Option<Option<String>>,
    pub current_alignment: Option<Option<Alignment>>,
    pub is_alive: Option<bool>,
    pub has_ghost_vote: Option<bool>,
    pub seat_position: Option<Option<i32>>,
    pub pick_order: Option<Option<i32>>,
    pub registered_role_id: Option<Option<String>>,
    pub storyteller_note: Option<Option<String>>,
    pub left_at: Option<Option<DateTime<Utc>>>,
}
