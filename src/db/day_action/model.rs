use chrono::NaiveDateTime;
use diesel::prelude::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::db::game::model::Game;
use crate::db::night_action::model::ActionStatus;

/// Modèle Diesel représentant une ligne de la table `day_actions` :
/// capacité utilisée de jour (ex. le Tueur), déclenchée par le joueur et validée par le conteur.
#[derive(
    Debug, Clone, Serialize, Deserialize, Queryable, Selectable, Identifiable, Associations,
)]
#[diesel(table_name = crate::db::schema::day_actions)]
#[diesel(check_for_backend(diesel::pg::Pg))]
#[diesel(belongs_to(Game))]
pub struct DayAction {
    pub id: Uuid,
    pub game_id: Uuid,
    pub round_number: i32,
    pub actor_id: Uuid,
    /// Rôle au titre duquel le joueur agit (le rôle affiché).
    pub role_id: Option<String>,
    pub action_type: String,
    pub status: ActionStatus,
    pub target_id: Option<Uuid>,
    pub storyteller_note: Option<String>,
    pub created_at: NaiveDateTime,
    pub resolved_at: Option<NaiveDateTime>,
}

/// Modèle pour les insertions (INSERT INTO). `status` vaut `RECEIVED` par défaut en DB.
#[derive(Debug, Insertable)]
#[diesel(table_name = crate::db::schema::day_actions)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct NewDayAction {
    pub game_id: Uuid,
    pub round_number: i32,
    pub actor_id: Uuid,
    pub role_id: Option<String>,
    pub action_type: String,
    pub target_id: Option<Uuid>,
}

/// Modèle pour les mises à jour partielles (UPDATE), lors de la décision du conteur.
/// Seuls les champs `Some` sont mis à jour ; `Some(None)` remet la colonne à NULL.
#[derive(Debug, Default, AsChangeset)]
#[diesel(table_name = crate::db::schema::day_actions)]
pub struct DayActionChangeset {
    pub status: Option<ActionStatus>,
    pub target_id: Option<Option<Uuid>>,
    pub storyteller_note: Option<Option<String>>,
    pub resolved_at: Option<Option<NaiveDateTime>>,
}
