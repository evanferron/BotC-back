//! Fin de partie : détectée automatiquement (Démon mort, deux vivants, Saint exécuté) ou déclarée
//! par le conteur, puis tous les rôles sont révélés.
//! Sous-module de `game` : il réutilise l'accès à la partie et le journal.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::common::state::AppState;

pub mod dto;
pub mod handler;
pub mod rules;
pub mod service;

/// Routes de la fin de partie (authentifiées via l'extracteur `AuthUser`).
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(handler::end_game)) // /games/{id}/end
        .routes(routes!(handler::get_summary)) // /games/{id}/summary
}
