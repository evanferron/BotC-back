//! Catalogue des scripts : liste des scripts et rôles publics d'un script.
//!
//! Données de référence, identiques pour tous : aucune information de partie ici,
//! donc rien qui puisse révéler une composition.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::common::state::AppState;

pub mod dto;
pub mod handler;
pub mod service;

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(handler::get_all)) // /scripts
        .routes(routes!(handler::get_by_id)) // /scripts/{id}
}
