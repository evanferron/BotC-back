//! Gestion de la table en cours de partie (design/C7 23d à 23g, J6 24e et 24g) : pause, conteur qui
//! passe la main ou ferme la table, joueur qui quitte la table.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::common::state::AppState;

pub mod dto;
pub mod guard;
pub mod handler;
pub mod service;

/// Routes de la table (conteur uniquement).
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(handler::pause)) // /games/{id}/pause
        .routes(routes!(handler::resume)) // /games/{id}/resume
        .routes(routes!(handler::transfer_storyteller)) // /games/{id}/storyteller
        .routes(routes!(handler::close)) // /games/{id}/close
}
