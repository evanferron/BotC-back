use axum::{Json, extract::State, http::StatusCode};

use crate::common::error::{ApiError, ErrorResponse};
use crate::common::extract::{AuthUser, UuidParam, ValidatedJson, ValidatedPath, ValidatedQuery};
use crate::common::pagination::{PaginatedResponse, PaginationParams, PaginationQuery};
use crate::common::state::AppState;
use crate::modules::user::dto::{UpdateUserRequest, UserResponse};
use crate::modules::user::service;

#[utoipa::path(
    get, path = "/users", tag = "users",
    security(("bearer_auth" = [])),
    params(PaginationQuery),
    responses(
        (status = 200, body = PaginatedResponse<UserResponse>),
        (status = 401, body = ErrorResponse),
    )
)]
pub async fn get_all(
    State(state): State<AppState>,
    _user: AuthUser,
    ValidatedQuery(pagination): ValidatedQuery<PaginationQuery>,
) -> Result<Json<PaginatedResponse<UserResponse>>, ApiError> {
    let mut conn = state.pool.get().await?;
    let params = PaginationParams::from(pagination);
    Ok(Json(service::get_all(&mut conn, params).await?))
}

#[utoipa::path(
    get, path = "/users/{id}", tag = "users",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "UUID de l'utilisateur")),
    responses(
        (status = 200, body = UserResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn get_by_id(
    State(state): State<AppState>,
    _user: AuthUser,
    ValidatedPath(params): ValidatedPath<UuidParam>,
) -> Result<Json<UserResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(service::get_by_id(&mut conn, params.id).await?))
}

#[utoipa::path(
    put, path = "/users/{id}", tag = "users",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "UUID de l'utilisateur")),
    request_body = UpdateUserRequest,
    responses(
        (status = 200, body = UserResponse),
        (status = 422, description = "Données invalides (VALIDATION_FAILED)", body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, description = "Pseudo déjà utilisé (PSEUDO_ALREADY_USED)", body = ErrorResponse),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<UuidParam>,
    ValidatedJson(payload): ValidatedJson<UpdateUserRequest>,
) -> Result<Json<UserResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::update(&mut conn, user.id, params.id, payload).await?,
    ))
}

#[utoipa::path(
    delete, path = "/users/{id}", tag = "users",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "UUID de l'utilisateur")),
    responses(
        (status = 204, description = "Utilisateur supprimé"),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, description = "Partie non terminée (ACCOUNT_IN_ACTIVE_GAME)", body = ErrorResponse),
    )
)]
pub async fn delete(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<UuidParam>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await?;
    service::delete(&mut conn, user.id, params.id).await?;
    Ok(StatusCode::NO_CONTENT)
}
