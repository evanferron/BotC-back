//! Grimoire du conteur : l'état complet de chaque joueur, et sa correction.
//! Sous-module de `game` : il réutilise l'accès à la partie et le journal.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::common::state::AppState;

pub mod dto;
pub mod handler;
pub mod service;

/// Routes du grimoire (conteur uniquement).
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(handler::get_grimoire)) // /games/{id}/grimoire
        .routes(routes!(handler::update_player_state)) // /games/{id}/players/{player_id}/state
}
