//! Nuit (conteur et joueurs), messages du conteur et rôles du script.
//! Sous-module de `game` : il réutilise l'accès à la partie et le journal de `game::service`.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::common::state::AppState;

pub mod autopilot;
pub mod dto;
pub mod effects;
pub mod handler;
pub mod info;
pub mod plan;
pub mod service;

/// Routes de la nuit (authentifiées via l'extracteur `AuthUser`).
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(handler::get_night)) // /games/{id}/night
        .routes(routes!(handler::add_step)) // /games/{id}/night/steps
        .routes(routes!(handler::activate_step)) // …/steps/{step_id}/activate
        .routes(routes!(handler::resolve_step)) // …/steps/{step_id}/resolve
        .routes(routes!(handler::skip_step)) // …/steps/{step_id}/skip
        .routes(routes!(handler::end_night)) // /games/{id}/night/end
        .routes(routes!(handler::start_night)) // /games/{id}/night/start
        .routes(routes!(handler::get_prompt)) // /games/{id}/night/prompt
        .routes(routes!(handler::respond)) // /games/{id}/night/prompt/respond
        .routes(routes!(handler::send_message)) // /games/{id}/players/{player_id}/messages
        .routes(routes!(handler::get_messages)) // /games/{id}/messages
        .routes(routes!(handler::read_message)) // /games/{id}/messages/{message_id}/read
        .routes(routes!(handler::get_script_roles)) // /games/{id}/roles
}
