use axum::extract::State;
use axum::http::StatusCode;

use crate::common::error::{ApiError, ErrorResponse};
use crate::common::extract::{AuthUser, ValidatedJson, ValidatedPath};
use crate::common::state::AppState;
use crate::modules::game::params::GameIdParams;
use crate::modules::game::table::dto::TransferStorytellerRequest;
use crate::modules::game::table::service;

/// Met la partie en pause : plus rien n'avance (réponses, votes, phases) jusqu'à la reprise.
#[utoipa::path(
    post, path = "/games/{id}/pause", tag = "table",
    security(("bearer_auth" = [])),
    params(("id" = uuid::Uuid, Path, description = "UUID du game")),
    responses(
        (status = 204, description = "Partie en pause"),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, description = "Partie pas en cours (WRONG_PHASE)", body = ErrorResponse),
    )
)]
pub async fn pause(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await?;
    service::pause(&mut conn, user.id, params.id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Reprend la partie mise en pause.
#[utoipa::path(
    post, path = "/games/{id}/resume", tag = "table",
    security(("bearer_auth" = [])),
    params(("id" = uuid::Uuid, Path, description = "UUID du game")),
    responses(
        (status = 204, description = "Partie reprise"),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, description = "Partie pas en cours (WRONG_PHASE)", body = ErrorResponse),
    )
)]
pub async fn resume(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await?;
    service::resume(&mut conn, user.id, params.id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Le conteur passe la main à un joueur, qui quitte sa place (son rôle reste au grimoire).
/// L'ancien conteur n'a plus accès à la partie.
#[utoipa::path(
    post, path = "/games/{id}/storyteller", tag = "table",
    security(("bearer_auth" = [])),
    params(("id" = uuid::Uuid, Path, description = "UUID du game")),
    request_body = TransferStorytellerRequest,
    responses(
        (status = 204, description = "Rôle de conteur transféré"),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 404, description = "Partie ou joueur introuvable", body = ErrorResponse),
        (status = 409, description = "Distribution en cours ou partie finie (WRONG_PHASE)", body = ErrorResponse),
    )
)]
pub async fn transfer_storyteller(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
    ValidatedJson(payload): ValidatedJson<TransferStorytellerRequest>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await?;
    service::transfer_storyteller(&mut conn, user.id, params.id, payload.player_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Ferme la table : la partie se termine pour tous, sans vainqueur.
#[utoipa::path(
    post, path = "/games/{id}/close", tag = "table",
    security(("bearer_auth" = [])),
    params(("id" = uuid::Uuid, Path, description = "UUID du game")),
    responses(
        (status = 204, description = "Table fermée"),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, description = "Partie déjà finie (WRONG_PHASE)", body = ErrorResponse),
    )
)]
pub async fn close(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await?;
    service::close(&mut conn, user.id, params.id).await?;
    Ok(StatusCode::NO_CONTENT)
}
