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
}

/// Modèle pour les insertions (INSERT INTO).
#[derive(Debug, Insertable)]
#[diesel(table_name = crate::db::schema::scripts)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct NewScript {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
}
