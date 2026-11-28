use diesel::prelude::*;

/// Modèle Diesel représentant une ligne de la table `scripts`.
/// L'id est un identifiant lisible (slug), ex. `trouble_brewing`.
#[derive(Debug, Clone, Queryable, Selectable, Identifiable)]
#[diesel(table_name = crate::db::schema::scripts)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct Script {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    /// Place des informations des Sbires dans la première nuit (échelle de `first_night_order`).
    pub minion_info_order: i32,
    /// Place des informations du Démon dans la première nuit.
    pub demon_info_order: i32,
}

/// Modèle pour les insertions (INSERT INTO).
#[derive(Debug, Insertable)]
#[diesel(table_name = crate::db::schema::scripts)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct NewScript {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub minion_info_order: i32,
    pub demon_info_order: i32,
}
