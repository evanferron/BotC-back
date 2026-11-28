//! Jour : conseil, nominations, votes publics et fin du jour (exécution, Vierge, Maire).
//! Sous-module de `game` : il réutilise l'accès à la partie, le journal et le passage à la nuit.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::common::state::AppState;

pub mod dto;
pub mod handler;
pub mod rules;
pub mod service;
pub mod slay;
pub mod votes;

/// Routes du jour (authentifiées via l'extracteur `AuthUser`).
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(handler::get_day)) // /games/{id}/day
        .routes(routes!(handler::set_council)) // /games/{id}/day/council
        .routes(routes!(handler::end_day)) // /games/{id}/day/end
        .routes(routes!(handler::slay)) // /games/{id}/day/slay
        .routes(routes!(handler::nominate)) // /games/{id}/nominations
        .routes(routes!(handler::cancel_nomination)) // /games/{id}/nominations/{nomination_id}
        .routes(routes!(handler::open_vote)) // …/{nomination_id}/open-vote
        .routes(routes!(handler::vote)) // …/{nomination_id}/vote
        .routes(routes!(handler::close_vote)) // …/{nomination_id}/close-vote
}
