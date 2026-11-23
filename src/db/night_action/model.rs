use chrono::{DateTime, Utc};
use diesel::prelude::*;
use diesel_derive_enum::DbEnum;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::db::game::model::Game;
use crate::db::role::model::ActionKind;

/// Modèle Diesel représentant une ligne de la table `night_actions` : une étape de nuit.
/// Les étapes sont générées à l'entrée de chaque nuit à partir de l'ordre de nuit des rôles en jeu.
/// `actor_id`, `target_id` et `second_target_id` référencent `game_players`.
#[derive(Debug, Clone, Queryable, Selectable, Identifiable, Associations)]
#[diesel(table_name = crate::db::schema::night_actions)]
#[diesel(check_for_backend(diesel::pg::Pg))]
#[diesel(belongs_to(Game))]
pub struct NightAction {
    pub id: Uuid,
    pub game_id: Uuid,
    pub round_number: i32,
    /// Position de l'étape dans la nuit.
    pub step_order: i32,
    /// Rôle réveillé ; `None` pour une étape sans rôle (ex. informations des Sbires et du Démon).
    pub role_id: Option<String>,
    /// Joueur réveillé ; `None` si l'étape ne concerne pas un joueur unique.
    pub actor_id: Option<Uuid>,
    /// Libellé technique de l'étape (ex. `imp_kill`, `minion_info`).
    pub action_type: String,
    pub action_kind: ActionKind,
    pub status: ActionStatus,
    pub target_id: Option<Uuid>,
    pub second_target_id: Option<Uuid>,
    pub target_role_id: Option<String>,
    pub storyteller_note: Option<String>,
    pub created_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
    /// Étape traitée par la nuit automatique : effets appliqués, information envoyée.
    pub effects_applied: bool,
}

/// Modèle pour les insertions (INSERT INTO). `status` vaut `PENDING` par défaut en DB.
#[derive(Debug, Insertable)]
#[diesel(table_name = crate::db::schema::night_actions)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct NewNightAction {
    pub game_id: Uuid,
    pub round_number: i32,
    pub step_order: i32,
    pub role_id: Option<String>,
    pub actor_id: Option<Uuid>,
    pub action_type: String,
    pub action_kind: ActionKind,
}

/// Modèle pour les mises à jour partielles (UPDATE).
/// Seuls les champs `Some` sont mis à jour ; `Some(None)` remet la colonne à NULL.
#[derive(Debug, Default, AsChangeset)]
#[diesel(table_name = crate::db::schema::night_actions)]
pub struct NightActionChangeset {
    pub step_order: Option<i32>,
    pub actor_id: Option<Option<Uuid>>,
    pub status: Option<ActionStatus>,
    pub target_id: Option<Option<Uuid>>,
    pub second_target_id: Option<Option<Uuid>>,
    pub target_role_id: Option<Option<String>>,
    pub storyteller_note: Option<Option<String>>,
    pub resolved_at: Option<Option<DateTime<Utc>>>,
    pub effects_applied: Option<bool>,
}

/// Statut d'une action de nuit ou de jour (enum PostgreSQL `action_status`, partagé avec `day_actions`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, DbEnum, Serialize, Deserialize, ToSchema)]
#[ExistingTypePath = "crate::db::schema::sql_types::ActionStatus"]
#[DbValueStyle = "SCREAMING_SNAKE_CASE"]
pub enum ActionStatus {
    /// Étape prévue, pas encore déclenchée par le conteur.
    Pending,
    /// Le joueur a reçu la demande, en attente de son choix.
    WaitingPlayer,
    /// Choix reçu, en attente de la décision du conteur.
    Received,
    /// Le conteur a validé le choix.
    Accepted,
    /// Le conteur a corrigé le choix (le choix d'origine est conservé dans `game_events`).
    Modified,
    /// Le conteur n'applique pas le choix.
    Ignored,
    /// Le conteur a passé l'étape.
    Skipped,
}
