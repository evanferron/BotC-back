use crate::db::role::model::Alignment;
use crate::db::user::model::User;
use chrono::{DateTime, Utc};
use diesel::prelude::*;
use diesel_derive_enum::DbEnum;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

/// Modèle Diesel représentant une ligne de la table `games`.
#[derive(Debug, Clone, Queryable, Selectable, Identifiable, Associations)]
#[diesel(table_name = crate::db::schema::games)]
#[diesel(check_for_backend(diesel::pg::Pg))]
#[diesel(belongs_to(User, foreign_key = storyteller_id))]
pub struct Game {
    pub id: Uuid,
    pub room_code: String,
    pub storyteller_id: Uuid,
    pub script_id: String,
    pub status: GameStatus,
    /// Nombre de joueurs prévu par la composition.
    pub player_count: i32,
    pub current_round: i32,
    /// Camp vainqueur, renseigné à la fin de la partie.
    pub winner: Option<Alignment>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// Raison de la fin, annoncée avec le camp vainqueur.
    pub end_reason: Option<String>,
    /// Mise en pause par le conteur : rien n'avance tant qu'elle n'a pas repris.
    pub paused_at: Option<DateTime<Utc>>,
}

/// Modèle pour les insertions (INSERT INTO).
/// Ne contient pas created_at / updated_at — gérés par la DB.
#[derive(Debug, Insertable)]
#[diesel(table_name = crate::db::schema::games)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct NewGame {
    pub room_code: String,
    pub storyteller_id: Uuid,
    pub script_id: String,
    pub status: GameStatus,
    pub player_count: i32,
    pub current_round: i32,
}

/// Modèle pour les mises à jour partielles (UPDATE).
/// Tous les champs sont optionnels — seuls les champs Some sont mis à jour.
/// `winner: Some(None)` remet le vainqueur à NULL.
#[derive(Debug, Default, AsChangeset)]
#[diesel(table_name = crate::db::schema::games)]
pub struct GameChangeset {
    pub status: Option<GameStatus>,
    pub player_count: Option<i32>,
    pub current_round: Option<i32>,
    pub winner: Option<Option<Alignment>>,
    pub end_reason: Option<Option<String>>,
    pub paused_at: Option<Option<DateTime<Utc>>>,
    pub storyteller_id: Option<Uuid>,
}

/// Phase de la partie (enum PostgreSQL `game_status`), dans l'ordre du déroulé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, DbEnum, Serialize, Deserialize, ToSchema)]
#[ExistingTypePath = "crate::db::schema::sql_types::GameStatus"]
#[DbValueStyle = "SCREAMING_SNAKE_CASE"]
pub enum GameStatus {
    /// Les joueurs rejoignent avec le code de partie.
    Lobby,
    /// Chaque joueur choisit une carte face cachée, à tour de rôle.
    Distribution,
    /// Première nuit.
    FirstNight,
    /// Jour, discussion libre.
    Day,
    /// Le conteur a convoqué le conseil (nominations).
    Council,
    /// Un vote est ouvert sur une nomination.
    Voting,
    /// Nuits suivantes.
    Night,
    /// Partie terminée.
    Ended,
}

impl GameStatus {
    /// Nuit, première comprise.
    pub fn is_night(self) -> bool {
        matches!(self, GameStatus::FirstNight | GameStatus::Night)
    }

    /// Jour, conseil et vote compris.
    pub fn is_day(self) -> bool {
        matches!(
            self,
            GameStatus::Day | GameStatus::Council | GameStatus::Voting
        )
    }
}
