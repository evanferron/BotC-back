use axum::{Json, extract::State};

use crate::common::error::{ApiError, ErrorResponse};
use crate::common::extract::{AuthUser, ValidatedJson, ValidatedPath};
use crate::common::state::AppState;
use crate::modules::game::grimoire::dto::{
    GrimoirePlayerResponse, ReorderSeatsRequest, UpdatePlayerStateRequest,
};
use crate::modules::game::grimoire::service;
use crate::modules::game::params::{GameIdParams, GamePlayerParams};

/// Grimoire : chaque joueur avec son état complet (rôle réel, rôle affiché, façade, équipe, note).
#[utoipa::path(
    get, path = "/games/{id}/grimoire", tag = "grimoire",
    security(("bearer_auth" = [])),
    params(("id" = uuid::Uuid, Path, description = "UUID du game")),
    responses(
        (status = 200, body = Vec<GrimoirePlayerResponse>),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn get_grimoire(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<Json<Vec<GrimoirePlayerResponse>>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::get_grimoire(&mut conn, user.id, params.id).await?,
    ))
}

/// Corrige l'état d'un joueur. Seuls les champs envoyés changent ; chaque correction est journalisée.
#[utoipa::path(
    put, path = "/games/{id}/players/{player_id}/state", tag = "grimoire",
    security(("bearer_auth" = [])),
    params(
        ("id" = uuid::Uuid, Path, description = "UUID du game"),
        ("player_id" = uuid::Uuid, Path, description = "UUID du joueur"),
    ),
    request_body = UpdatePlayerStateRequest,
    responses(
        (status = 200, body = GrimoirePlayerResponse),
        (status = 400, description = "Rôle hors du script (BAD_REQUEST)", body = ErrorResponse),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 404, description = "PLAYER_NOT_FOUND", body = ErrorResponse),
        (status = 409, description = "Partie pas en cours (WRONG_PHASE)", body = ErrorResponse),
    )
)]
pub async fn update_player_state(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GamePlayerParams>,
    ValidatedJson(payload): ValidatedJson<UpdatePlayerStateRequest>,
) -> Result<Json<GrimoirePlayerResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::update_player_state(&mut conn, user.id, params.id, params.player_id, payload)
            .await?,
    ))
}

/// Réordonne la table pour reproduire les places réelles. Renvoie le grimoire dans le nouvel ordre.
#[utoipa::path(
    put, path = "/games/{id}/seats", tag = "grimoire",
    security(("bearer_auth" = [])),
    params(("id" = uuid::Uuid, Path, description = "UUID du game")),
    request_body = ReorderSeatsRequest,
    responses(
        (status = 200, body = Vec<GrimoirePlayerResponse>),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, description = "Pas de places avant la distribution, ni après la fin (WRONG_PHASE)", body = ErrorResponse),
        (status = 422, description = "La liste ne contient pas exactement les joueurs de la partie (VALIDATION_FAILED)", body = ErrorResponse),
    )
)]
pub async fn reorder_seats(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
    ValidatedJson(payload): ValidatedJson<ReorderSeatsRequest>,
) -> Result<Json<Vec<GrimoirePlayerResponse>>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::reorder_seats(&mut conn, user.id, params.id, payload).await?,
    ))
}
