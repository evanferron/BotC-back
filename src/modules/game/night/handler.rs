use axum::{Json, extract::State, http::StatusCode};
use serde::Deserialize;
use uuid::Uuid;
use validator::Validate;

use crate::common::error::{ApiError, ErrorResponse};
use crate::common::extract::{AuthUser, ValidatedJson, ValidatedPath};
use crate::common::state::AppState;
use crate::modules::game::dto::RoleSummary;
use crate::modules::game::night::dto::{
    AddStepRequest, EndNightRequest, EndNightResponse, MessageResponse, NightPromptResponse,
    NightResponse, ResolveStepRequest, SendMessageRequest, StepChoice,
};
use crate::modules::game::night::service;
use crate::modules::game::params::{GameIdParams, GamePlayerParams};

#[derive(Deserialize, Validate)]
pub struct NightStepParams {
    pub id: Uuid,
    pub step_id: Uuid,
}

#[derive(Deserialize, Validate)]
pub struct MessageParams {
    pub id: Uuid,
    pub message_id: Uuid,
}

// ---------------------------------------------------------------------------
// Conteur
// ---------------------------------------------------------------------------

/// Étapes de la nuit en cours (ou de la dernière nuit jouée).
#[utoipa::path(
    get, path = "/games/{id}/night", tag = "night",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "UUID du game")),
    responses(
        (status = 200, body = NightResponse),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn get_night(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<Json<NightResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::get_night(&mut conn, user.id, params.id).await?,
    ))
}

/// Ajoute une étape à la fin de la nuit.
#[utoipa::path(
    post, path = "/games/{id}/night/steps", tag = "night",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "UUID du game")),
    request_body = AddStepRequest,
    responses(
        (status = 204, description = "Étape ajoutée"),
        (status = 422, description = "Données invalides (VALIDATION_FAILED)", body = ErrorResponse),
        (status = 400, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 409, description = "Hors de la nuit", body = ErrorResponse),
    )
)]
pub async fn add_step(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
    ValidatedJson(payload): ValidatedJson<AddStepRequest>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await?;
    service::add_step(&mut conn, user.id, params.id, payload).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Active une étape : le joueur concerné reçoit sa demande.
#[utoipa::path(
    post, path = "/games/{id}/night/steps/{step_id}/activate", tag = "night",
    security(("bearer_auth" = [])),
    params(
        ("id" = Uuid, Path, description = "UUID du game"),
        ("step_id" = Uuid, Path, description = "UUID de l'étape"),
    ),
    responses(
        (status = 204, description = "Étape activée"),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, description = "Étape déjà activée, rôle absent ou hors de la nuit", body = ErrorResponse),
    )
)]
pub async fn activate_step(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<NightStepParams>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await?;
    service::activate_step(&mut conn, user.id, params.id, params.step_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Accepte, modifie ou ignore le choix d'un joueur (ou choisit à sa place).
#[utoipa::path(
    post, path = "/games/{id}/night/steps/{step_id}/resolve", tag = "night",
    security(("bearer_auth" = [])),
    params(
        ("id" = Uuid, Path, description = "UUID du game"),
        ("step_id" = Uuid, Path, description = "UUID de l'étape"),
    ),
    request_body = ResolveStepRequest,
    responses(
        (status = 204, description = "Étape résolue"),
        (status = 422, description = "Données invalides (VALIDATION_FAILED)", body = ErrorResponse),
        (status = 400, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse),
    )
)]
pub async fn resolve_step(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<NightStepParams>,
    ValidatedJson(payload): ValidatedJson<ResolveStepRequest>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await?;
    service::resolve_step(&mut conn, user.id, params.id, params.step_id, payload).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Passe une étape.
#[utoipa::path(
    post, path = "/games/{id}/night/steps/{step_id}/skip", tag = "night",
    security(("bearer_auth" = [])),
    params(
        ("id" = Uuid, Path, description = "UUID du game"),
        ("step_id" = Uuid, Path, description = "UUID de l'étape"),
    ),
    responses(
        (status = 204, description = "Étape passée"),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse),
    )
)]
pub async fn skip_step(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<NightStepParams>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await?;
    service::skip_step(&mut conn, user.id, params.id, params.step_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Clôt la nuit : morts annoncés, passage au jour.
#[utoipa::path(
    post, path = "/games/{id}/night/end", tag = "night",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "UUID du game")),
    request_body = EndNightRequest,
    responses(
        (status = 200, body = EndNightResponse),
        (status = 422, description = "Données invalides (VALIDATION_FAILED)", body = ErrorResponse),
        (status = 400, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 409, description = "Hors de la nuit", body = ErrorResponse),
    )
)]
pub async fn end_night(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
    ValidatedJson(payload): ValidatedJson<EndNightRequest>,
) -> Result<Json<EndNightResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::end_night(&mut conn, user.id, params.id, payload).await?,
    ))
}

/// Fait tomber la nuit depuis le jour.
#[utoipa::path(
    post, path = "/games/{id}/night/start", tag = "night",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "UUID du game")),
    responses(
        (status = 204, description = "Nuit commencée"),
        (status = 403, body = ErrorResponse),
        (status = 409, description = "Pas pendant le jour", body = ErrorResponse),
    )
)]
pub async fn start_night(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await?;
    service::start_night(&mut conn, user.id, params.id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Envoie une information privée à un joueur.
#[utoipa::path(
    post, path = "/games/{id}/players/{player_id}/messages", tag = "night",
    security(("bearer_auth" = [])),
    params(
        ("id" = Uuid, Path, description = "UUID du game"),
        ("player_id" = Uuid, Path, description = "UUID du joueur destinataire"),
    ),
    request_body = SendMessageRequest,
    responses(
        (status = 201, body = MessageResponse),
        (status = 400, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn send_message(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GamePlayerParams>,
    ValidatedJson(payload): ValidatedJson<SendMessageRequest>,
) -> Result<(StatusCode, Json<MessageResponse>), ApiError> {
    let mut conn = state.pool.get().await?;
    let message =
        service::send_message(&mut conn, user.id, params.id, params.player_id, payload).await?;
    Ok((StatusCode::CREATED, Json(message)))
}

// ---------------------------------------------------------------------------
// Joueur
// ---------------------------------------------------------------------------

/// Demande en cours du joueur, ou `null` : même forme pour tous.
#[utoipa::path(
    get, path = "/games/{id}/night/prompt", tag = "night",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "UUID du game")),
    responses(
        (status = 200, body = NightPromptResponse),
        (status = 403, description = "Réservé aux joueurs", body = ErrorResponse),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn get_prompt(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<Json<NightPromptResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::get_prompt(&mut conn, user.id, params.id).await?,
    ))
}

/// Le joueur envoie son choix.
#[utoipa::path(
    post, path = "/games/{id}/night/prompt/respond", tag = "night",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "UUID du game")),
    request_body = StepChoice,
    responses(
        (status = 204, description = "Choix envoyé"),
        (status = 422, description = "Données invalides (VALIDATION_FAILED)", body = ErrorResponse),
        (status = 400, description = "Choix au mauvais format", body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 409, description = "Aucune demande en cours", body = ErrorResponse),
    )
)]
pub async fn respond(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
    ValidatedJson(payload): ValidatedJson<StepChoice>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await?;
    service::respond(&mut conn, user.id, params.id, payload).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Messages reçus par le joueur.
#[utoipa::path(
    get, path = "/games/{id}/messages", tag = "night",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "UUID du game")),
    responses(
        (status = 200, body = Vec<MessageResponse>),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn get_messages(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<Json<Vec<MessageResponse>>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::get_messages(&mut conn, user.id, params.id).await?,
    ))
}

/// Le joueur a lu un message.
#[utoipa::path(
    post, path = "/games/{id}/messages/{message_id}/read", tag = "night",
    security(("bearer_auth" = [])),
    params(
        ("id" = Uuid, Path, description = "UUID du game"),
        ("message_id" = Uuid, Path, description = "UUID du message"),
    ),
    responses(
        (status = 204, description = "Message lu"),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn read_message(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<MessageParams>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await?;
    service::read_message(&mut conn, user.id, params.id, params.message_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Rôles du script de la partie.
#[utoipa::path(
    get, path = "/games/{id}/roles", tag = "night",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "UUID du game")),
    responses(
        (status = 200, body = Vec<RoleSummary>),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn get_script_roles(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<Json<Vec<RoleSummary>>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::get_script_roles(&mut conn, user.id, params.id).await?,
    ))
}
