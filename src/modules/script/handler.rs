use axum::Json;
use axum::extract::State;

use crate::common::error::{ApiError, ErrorResponse};
use crate::common::extract::{AuthUser, ValidatedPath};
use crate::common::state::AppState;
use crate::modules::script::dto::{ScriptDetailResponse, ScriptIdParams, ScriptResponse};
use crate::modules::script::service;

/// Liste des scripts disponibles.
#[utoipa::path(
    get, path = "/scripts", tag = "scripts",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, body = Vec<ScriptResponse>),
        (status = 401, body = ErrorResponse),
    )
)]
pub async fn get_all(
    State(state): State<AppState>,
    _user: AuthUser,
) -> Result<Json<Vec<ScriptResponse>>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(service::get_all(&mut conn).await?))
}

/// Un script et l'ensemble de ses rôles (textes publics, sans ordre de nuit).
#[utoipa::path(
    get, path = "/scripts/{id}", tag = "scripts",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Identifiant du script, ex. trouble_brewing")),
    responses(
        (status = 200, body = ScriptDetailResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, description = "Script inconnu (SCRIPT_NOT_FOUND)", body = ErrorResponse),
    )
)]
pub async fn get_by_id(
    State(state): State<AppState>,
    _user: AuthUser,
    ValidatedPath(params): ValidatedPath<ScriptIdParams>,
) -> Result<Json<ScriptDetailResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(service::get_by_id(&mut conn, &params.id).await?))
}
