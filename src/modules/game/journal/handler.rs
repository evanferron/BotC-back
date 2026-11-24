use axum::{Json, extract::State};

use crate::common::error::{ApiError, ErrorResponse};
use crate::common::extract::{AuthUser, ValidatedPath};
use crate::common::state::AppState;
use crate::modules::game::journal::dto::{JournalResponse, UndoResponse};
use crate::modules::game::journal::service;
use crate::modules::game::params::GameIdParams;

/// Journal de la partie pour le conteur : chaque action, choix de nuit et information compris.
#[utoipa::path(
    get, path = "/games/{id}/journal", tag = "journal",
    security(("bearer_auth" = [])),
    params(("id" = uuid::Uuid, Path, description = "UUID du game")),
    responses(
        (status = 200, body = JournalResponse),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn get_journal(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<Json<JournalResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::get_journal(&mut conn, user.id, params.id).await?,
    ))
}

/// Annule la dernière action du conteur (et ce qui l'a suivi).
#[utoipa::path(
    post, path = "/games/{id}/undo", tag = "journal",
    security(("bearer_auth" = [])),
    params(("id" = uuid::Uuid, Path, description = "UUID du game")),
    responses(
        (status = 200, body = UndoResponse),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, description = "Rien à annuler (NOTHING_TO_UNDO)", body = ErrorResponse),
    )
)]
pub async fn undo(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<Json<UndoResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(service::undo(&mut conn, user.id, params.id).await?))
}
