use crate::db::user::model::User;
use chrono::NaiveDateTime;
use diesel::prelude::*;
use diesel_derive_enum::DbEnum;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

/// Modèle Diesel représentant une ligne de la table `games`.
#[derive(
    Debug, Clone, Serialize, Deserialize, Queryable, Selectable, Identifiable, Associations,
)]
#[diesel(table_name = crate::db::schema::games)]
#[diesel(check_for_backend(diesel::pg::Pg))]
#[diesel(belongs_to(User, foreign_key = storyteller_id))]
pub struct Game {
    pub id: Uuid,
    pub room_code: String,
    pub storyteller_id: Uuid,
    pub script_id: Option<String>,
    pub status: GameStatus,
    pub current_round: i32,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

/// Modèle pour les insertions (INSERT INTO).
/// Ne contient pas created_at / updated_at — gérés par la DB.
#[derive(Debug, Insertable)]
#[diesel(table_name = crate::db::schema::games)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct NewGame {
    pub room_code: String,
    pub storyteller_id: Uuid,
    pub script_id: Option<String>,
    pub status: GameStatus,
    pub current_round: i32,
}

/// Modèle pour les mises à jour partielles (UPDATE).
/// Tous les champs sont optionnels — seuls les champs Some sont mis à jour.
#[derive(Debug, AsChangeset)]
#[diesel(table_name = crate::db::schema::games)]
pub struct GameChangeset {
    // TODO: ajoute les champs modifiables
    pub status: Option<GameStatus>,
}

#[derive(Debug, Clone, PartialEq, DbEnum, serde::Serialize, serde::Deserialize, ToSchema)]
#[ExistingTypePath = "crate::db::schema::sql_types::GameStatus"]
#[DbValueStyle = "SCREAMING_SNAKE_CASE"]
pub enum GameStatus {
    Lobby,
    FirstNight,
    Day,
    Night,
    Ended,
}
