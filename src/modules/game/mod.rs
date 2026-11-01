use axum::middleware::from_fn_with_state;
use axum::{Router, routing::get};

use crate::core::middlewares::auth::require_auth;
use crate::core::middlewares::rate_limit::rate_limit_by_user;
use crate::infra::state::AppState;

pub mod dto;
pub mod handler;
pub mod params;
pub mod service;

pub fn routes(state: AppState) -> Router {
    Router::new()
        .route("/games", get(handler::get_all).post(handler::create))
        .route(
            "/games/{id}",
            get(handler::get_by_id)
                .put(handler::update)
                .delete(handler::delete),
        )
        .route_layer(from_fn_with_state(state.clone(), rate_limit_by_user))
        .route_layer(from_fn_with_state(state.clone(), require_auth))
        .with_state(state)
}
