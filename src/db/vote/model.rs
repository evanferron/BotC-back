use chrono::{DateTime, Utc};
use diesel::prelude::*;
use uuid::Uuid;

use crate::db::nomination::model::Nomination;

/// Modèle Diesel représentant une ligne de la table `votes`.
/// `voter_id` référence `game_players`. Un seul vote par joueur et par nomination.
#[derive(Debug, Clone, Queryable, Selectable, Identifiable, Associations)]
#[diesel(table_name = crate::db::schema::votes)]
#[diesel(check_for_backend(diesel::pg::Pg))]
#[diesel(belongs_to(Nomination))]
pub struct Vote {
    pub id: Uuid,
    pub nomination_id: Uuid,
    pub voter_id: Uuid,
    /// `true` = pour, `false` = contre.
    pub is_yes: bool,
    /// Vote d'un joueur mort qui consomme son vote fantôme.
    pub used_ghost_vote: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Modèle pour les insertions (INSERT INTO).
#[derive(Debug, Insertable)]
#[diesel(table_name = crate::db::schema::votes)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct NewVote {
    pub nomination_id: Uuid,
    pub voter_id: Uuid,
    pub is_yes: bool,
    pub used_ghost_vote: bool,
}
