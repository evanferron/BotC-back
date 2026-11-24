use axum::{Json, extract::State};

use crate::common::error::{ApiError, ErrorResponse};
use crate::common::extract::{AuthUser, ValidatedJson, ValidatedPath};
use crate::common::state::AppState;
use crate::modules::game::end::dto::{EndGameRequest, EndGameResponse, SummaryResponse};
use crate::modules::game::end::service;
use crate::modules::game::params::GameIdParams;

/// Le conteur déclare la fin de la partie (ou corrige le camp d'une partie terminée).
#[utoipa::path(
    post, path = "/games/{id}/end", tag = "end",
    security(("bearer_auth" = [])),
    params(("id" = uuid::Uuid, Path, description = "UUID du game")),
    request_body = EndGameRequest,
    responses(
        (status = 200, body = EndGameResponse),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 409, description = "Partie pas encore commencée (WRONG_PHASE)", body = ErrorResponse),
        (status = 422, description = "Données invalides (VALIDATION_FAILED)", body = ErrorResponse),
    )
)]
pub async fn end_game(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
    ValidatedJson(payload): ValidatedJson<EndGameRequest>,
) -> Result<Json<EndGameResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::end_game(&mut conn, user.id, params.id, payload).await?,
    ))
}

/// Récapitulatif d'une partie terminée : camp vainqueur et rôles révélés.
#[utoipa::path(
    get, path = "/games/{id}/summary", tag = "end",
    security(("bearer_auth" = [])),
    params(("id" = uuid::Uuid, Path, description = "UUID du game")),
    responses(
        (status = 200, body = SummaryResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, description = "Partie pas terminée (WRONG_PHASE)", body = ErrorResponse),
    )
)]
pub async fn get_summary(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<Json<SummaryResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::get_summary(&mut conn, user.id, params.id).await?,
    ))
}
