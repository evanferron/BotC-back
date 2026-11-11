use chrono::NaiveDateTime;
use diesel::prelude::*;
use diesel_derive_enum::DbEnum;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::db::game::model::Game;

/// Modèle Diesel représentant une ligne de la table `nominations`.
/// `nominee_id` et `nominator_id` référencent `game_players`.
#[derive(
    Debug, Clone, Serialize, Deserialize, Queryable, Selectable, Identifiable, Associations,
)]
#[diesel(table_name = crate::db::schema::nominations)]
#[diesel(check_for_backend(diesel::pg::Pg))]
#[diesel(belongs_to(Game))]
pub struct Nomination {
    pub id: Uuid,
    pub game_id: Uuid,
    pub round_number: i32,
    pub nominee_id: Uuid,
    pub nominator_id: Option<Uuid>,
    pub status: NominationStatus,
    /// Nombre de votes « pour », calculé à la clôture.
    pub yes_count: Option<i32>,
    /// Décision du conteur après le vote (`None` tant qu'il n'a pas tranché).
    pub executed: Option<bool>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

/// Modèle pour les insertions (INSERT INTO). `status` vaut `NOMINATED` par défaut en DB.
#[derive(Debug, Insertable)]
#[diesel(table_name = crate::db::schema::nominations)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct NewNomination {
    pub game_id: Uuid,
    pub round_number: i32,
    pub nominee_id: Uuid,
    pub nominator_id: Option<Uuid>,
}

/// Modèle pour les mises à jour partielles (UPDATE).
/// Seuls les champs `Some` sont mis à jour ; `Some(None)` remet la colonne à NULL.
#[derive(Debug, Default, AsChangeset)]
#[diesel(table_name = crate::db::schema::nominations)]
pub struct NominationChangeset {
    pub status: Option<NominationStatus>,
    pub yes_count: Option<Option<i32>>,
    pub executed: Option<Option<bool>>,
}

/// Statut d'une nomination (enum PostgreSQL `nomination_status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, DbEnum, Serialize, Deserialize, ToSchema)]
#[ExistingTypePath = "crate::db::schema::sql_types::NominationStatus"]
#[DbValueStyle = "SCREAMING_SNAKE_CASE"]
pub enum NominationStatus {
    /// Le conteur a enregistré la nomination.
    Nominated,
    /// Le vote est ouvert.
    Voting,
    /// Vote clos et décompté.
    Closed,
    /// Nomination annulée par le conteur.
    Cancelled,
}
