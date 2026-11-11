use chrono::NaiveDateTime;
use diesel::prelude::*;
use diesel_derive_enum::DbEnum;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::db::game::model::Game;

/// Modèle Diesel représentant une ligne de la table `player_messages` :
/// message privé du conteur vers un joueur. À n'envoyer qu'à son destinataire.
#[derive(
    Debug, Clone, Serialize, Deserialize, Queryable, Selectable, Identifiable, Associations,
)]
#[diesel(table_name = crate::db::schema::player_messages)]
#[diesel(check_for_backend(diesel::pg::Pg))]
#[diesel(belongs_to(Game))]
pub struct PlayerMessage {
    pub id: Uuid,
    pub game_id: Uuid,
    pub recipient_id: Uuid,
    /// Étape de nuit à laquelle le message répond (facultatif).
    pub night_action_id: Option<Uuid>,
    pub round_number: i32,
    pub kind: MessageKind,
    pub content: Option<String>,
    /// Données structurées selon `kind` (joueurs, rôles, nombre, oui/non…).
    pub payload: serde_json::Value,
    pub created_at: NaiveDateTime,
    pub read_at: Option<NaiveDateTime>,
}

/// Modèle pour les insertions (INSERT INTO).
#[derive(Debug, Insertable)]
#[diesel(table_name = crate::db::schema::player_messages)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct NewPlayerMessage {
    pub game_id: Uuid,
    pub recipient_id: Uuid,
    pub night_action_id: Option<Uuid>,
    pub round_number: i32,
    pub kind: MessageKind,
    pub content: Option<String>,
    pub payload: serde_json::Value,
}

/// Forme d'un message du conteur (enum PostgreSQL `message_kind`),
/// qui détermine l'écran affiché au joueur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, DbEnum, Serialize, Deserialize, ToSchema)]
#[ExistingTypePath = "crate::db::schema::sql_types::MessageKind"]
#[DbValueStyle = "SCREAMING_SNAKE_CASE"]
pub enum MessageKind {
    /// Texte libre.
    Text,
    /// Un ou plusieurs joueurs montrés.
    Players,
    /// Un ou plusieurs rôles montrés.
    Roles,
    /// Un nombre.
    Number,
    /// Oui ou non.
    YesNo,
    /// Informations de départ des Sbires et du Démon (alliés, rôles bluff).
    TeamInfo,
}
