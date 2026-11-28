//! Journal du conteur et annulation de ses actions (design/C7 23a et 23b).

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::common::state::AppState;

pub mod dto;
pub mod format;
pub mod handler;
pub mod log;
pub mod service;

/// Routes du journal (conteur uniquement).
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(handler::get_journal)) // /games/{id}/journal
        .routes(routes!(handler::undo)) // /games/{id}/undo
}
