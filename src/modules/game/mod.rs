use axum::middleware::from_fn_with_state;
use axum::{
    Router,
    routing::{delete, get, post},
};

use crate::core::middlewares::auth::require_auth;
use crate::core::middlewares::rate_limit::rate_limit_by_user;
use crate::infra::state::AppState;

pub mod composition;
pub mod dto;
pub mod handler;
pub mod params;
pub mod service;

pub fn routes(state: AppState) -> Router {
    let mut router = Router::new()
        .route("/games", get(handler::get_all).post(handler::create))
        // Route statique : prioritaire sur `/games/{id}`
        .route("/games/join", post(handler::join))
        .route(
            "/games/{id}",
            get(handler::get_by_id)
                .put(handler::update)
                .delete(handler::delete),
        )
        .route("/games/{id}/players", get(handler::get_players))
        .route(
            "/games/{id}/players/{player_id}",
            delete(handler::kick_player),
        )
        .route("/games/{id}/leave", post(handler::leave))
        .route("/games/{id}/start", post(handler::start))
        .route("/games/{id}/cards", get(handler::get_cards))
        .route(
            "/games/{id}/cards/{position}/pick",
            post(handler::pick_card),
        );

    // Outils pour tester une partie seul : la route n'existe pas en production
    if !state
        .config
        .server
        .environment
        .eq_ignore_ascii_case("production")
    {
        router = router.route("/games/{id}/dev/fill", post(handler::dev_fill));
    }

    router
        .route_layer(from_fn_with_state(state.clone(), rate_limit_by_user))
        .route_layer(from_fn_with_state(state.clone(), require_auth))
        .with_state(state)
}
