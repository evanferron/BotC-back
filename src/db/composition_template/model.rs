use diesel::prelude::*;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Modèle Diesel représentant une ligne de la table `composition_templates` :
/// répartition des types de personnage pour un nombre de joueurs donné.
/// Données de référence, remplies par la migration.
#[derive(Debug, Clone, Serialize, Deserialize, Queryable, Selectable, Identifiable, ToSchema)]
#[diesel(table_name = crate::db::schema::composition_templates)]
#[diesel(primary_key(player_count))]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct CompositionTemplate {
    pub player_count: i32,
    pub townsfolk: i32,
    pub outsiders: i32,
    pub minions: i32,
    pub demons: i32,
}
