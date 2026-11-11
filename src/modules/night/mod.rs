use axum::middleware::from_fn_with_state;
use axum::{
    Router,
    routing::{get, post},
};

use crate::core::middlewares::auth::require_auth;
use crate::core::middlewares::rate_limit::rate_limit_by_user;
use crate::infra::state::AppState;

pub mod dto;
pub mod handler;
pub mod plan;
pub mod service;

/// Nuit (conteur et joueurs), messages du conteur et rôles du script.
pub fn routes(state: AppState) -> Router {
    Router::new()
        .route("/games/{id}/night", get(handler::get_night))
        .route("/games/{id}/night/steps", post(handler::add_step))
        .route(
            "/games/{id}/night/steps/{step_id}/activate",
            post(handler::activate_step),
        )
        .route(
            "/games/{id}/night/steps/{step_id}/resolve",
            post(handler::resolve_step),
        )
        .route(
            "/games/{id}/night/steps/{step_id}/skip",
            post(handler::skip_step),
        )
        .route("/games/{id}/night/end", post(handler::end_night))
        .route("/games/{id}/night/start", post(handler::start_night))
        .route("/games/{id}/night/prompt", get(handler::get_prompt))
        .route("/games/{id}/night/prompt/respond", post(handler::respond))
        .route(
            "/games/{id}/players/{player_id}/messages",
            post(handler::send_message),
        )
        .route("/games/{id}/messages", get(handler::get_messages))
        .route(
            "/games/{id}/messages/{message_id}/read",
            post(handler::read_message),
        )
        .route("/games/{id}/roles", get(handler::get_script_roles))
        .route_layer(from_fn_with_state(state.clone(), rate_limit_by_user))
        .route_layer(from_fn_with_state(state.clone(), require_auth))
        .with_state(state)
}
