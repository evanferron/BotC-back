//! Composition d'une partie : les rôles en jeu, choisis par le conteur pendant le lobby ou tirés au
//! hasard au lancement selon la répartition conseillée.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::common::state::AppState;

pub mod draw;
pub mod dto;
pub mod handler;
pub mod presets;
pub mod rules;
pub mod service;

pub use draw::{DrawnCard, draw_composition, shuffled_positions};

/// Routes de la composition (conteur uniquement).
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(handler::get_composition, handler::set_composition)) // /games/{id}/composition
        .routes(routes!(handler::get_suggestions)) // /games/{id}/composition/suggestions
        .routes(routes!(handler::draw)) // /games/{id}/composition/draw
}
