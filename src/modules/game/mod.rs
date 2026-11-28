//! Parties : création, lobby, lancement et distribution des rôles.
//! La nuit (`night`) et le jour (`day`) sont des sous-modules : ils partagent l'accès à la partie et le journal.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::common::state::AppState;

pub mod access;
pub mod composition;
pub mod day;
pub mod dev;
pub mod distribution;
pub mod dto;
pub mod end;
pub mod grimoire;
pub mod handler;
pub mod journal;
pub mod lobby;
pub mod night;
pub mod params;
pub mod roles;
pub mod table;
pub mod tokens;
pub mod undo;

/// Routes des parties (authentifiées via l'extracteur `AuthUser`), plus celles de la nuit et du jour.
/// Le chemin et la méthode de chaque route sont ceux déclarés dans `#[utoipa::path]`.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(handler::get_all, handler::create)) // /games
        .routes(routes!(handler::join)) // /games/join
        .routes(routes!(handler::get_by_id, handler::delete)) // /games/{id}
        .routes(routes!(handler::get_players)) // /games/{id}/players
        .routes(routes!(handler::kick_player)) // /games/{id}/players/{player_id}
        .routes(routes!(handler::leave)) // /games/{id}/leave
        .routes(routes!(handler::start)) // /games/{id}/start
        .routes(routes!(handler::get_cards)) // /games/{id}/cards
        .routes(routes!(handler::pick_card)) // /games/{id}/cards/{position}/pick
        .routes(routes!(handler::dev_fill)) // /games/{id}/dev/fill (refusée en production)
        .merge(composition::routes())
        .merge(night::routes())
        .merge(day::routes())
        .merge(grimoire::routes())
        .merge(end::routes())
        .merge(journal::routes())
        .merge(table::routes())
}
