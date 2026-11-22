use axum::{Json, extract::State};

use crate::common::error::{ApiError, ErrorResponse};
use crate::common::extract::{AuthUser, ValidatedJson, ValidatedPath};
use crate::common::state::AppState;
use crate::modules::game::composition::dto::{CompositionResponse, SetCompositionRequest};
use crate::modules::game::composition::service;
use crate::modules::game::params::GameIdParams;

/// Composition de la partie et répartition conseillée pour son nombre de joueurs.
#[utoipa::path(
    get, path = "/games/{id}/composition", tag = "composition",
    security(("bearer_auth" = [])),
    params(("id" = uuid::Uuid, Path, description = "UUID du game")),
    responses(
        (status = 200, body = CompositionResponse),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn get_composition(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<Json<CompositionResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::get_composition(&mut conn, user.id, params.id).await?,
    ))
}

/// Choisit les rôles en jeu, pendant le lobby. Une liste vide revient au tirage au hasard.
#[utoipa::path(
    put, path = "/games/{id}/composition", tag = "composition",
    security(("bearer_auth" = [])),
    params(("id" = uuid::Uuid, Path, description = "UUID du game")),
    request_body = SetCompositionRequest,
    responses(
        (status = 200, body = CompositionResponse),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, description = "Partie déjà lancée (WRONG_PHASE)", body = ErrorResponse),
        (status = 422, description = "Composition injouable (INVALID_COMPOSITION)", body = ErrorResponse),
    )
)]
pub async fn set_composition(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
    ValidatedJson(payload): ValidatedJson<SetCompositionRequest>,
) -> Result<Json<CompositionResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::set_composition(&mut conn, user.id, params.id, payload).await?,
    ))
}
