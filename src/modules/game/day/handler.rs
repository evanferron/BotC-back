use axum::{Json, extract::State, http::StatusCode};

use crate::common::error::{ApiError, ErrorResponse};
use crate::common::extract::{AuthUser, ValidatedJson, ValidatedPath};
use crate::common::state::AppState;
use crate::modules::game::day::dto::{
    CouncilRequest, DayResponse, EndDayRequest, EndDayResponse, NominateRequest, NominateResponse,
    NominationParams, SlayRequest, SlayResponse, VoteRequest,
};
use crate::modules::game::day::{service, slay, votes};
use crate::modules::game::params::GameIdParams;

/// État du jour : nominations, votes (publics), seuil et joueur sur l'échafaud.
#[utoipa::path(
    get, path = "/games/{id}/day", tag = "day",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "UUID du game")),
    responses(
        (status = 200, body = DayResponse),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn get_day(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<Json<DayResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(service::get_day(&mut conn, user.id, params.id).await?))
}

/// Ouvre ou ferme le conseil.
#[utoipa::path(
    post, path = "/games/{id}/day/council", tag = "day",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "UUID du game")),
    request_body = CouncilRequest,
    responses(
        (status = 204, description = "Conseil ouvert ou fermé"),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 409, description = "Hors du jour, ou vote en cours (WRONG_PHASE)", body = ErrorResponse),
    )
)]
pub async fn set_council(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
    ValidatedJson(payload): ValidatedJson<CouncilRequest>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await?;
    service::set_council(&mut conn, user.id, params.id, payload.open).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Enregistre une nomination. La Vierge s'applique automatiquement, sauf si le conteur la neutralise.
#[utoipa::path(
    post, path = "/games/{id}/nominations", tag = "day",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "UUID du game")),
    request_body = NominateRequest,
    responses(
        (status = 201, body = NominateResponse),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 404, description = "Joueur inconnu (PLAYER_NOT_FOUND)", body = ErrorResponse),
        (status = 409, description = "Hors du jour, ou nomination interdite (NOMINATION_NOT_ALLOWED)", body = ErrorResponse),
    )
)]
pub async fn nominate(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
    ValidatedJson(payload): ValidatedJson<NominateRequest>,
) -> Result<(StatusCode, Json<NominateResponse>), ApiError> {
    let mut conn = state.pool.get().await?;
    let response = votes::nominate(&mut conn, user.id, params.id, payload).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

/// Annule une nomination ; un vote en cours est effacé et les votes fantômes sont rendus.
#[utoipa::path(
    delete, path = "/games/{id}/nominations/{nomination_id}", tag = "day",
    security(("bearer_auth" = [])),
    params(
        ("id" = Uuid, Path, description = "UUID du game"),
        ("nomination_id" = Uuid, Path, description = "UUID de la nomination"),
    ),
    responses(
        (status = 204, description = "Nomination annulée"),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 404, description = "NOMINATION_NOT_FOUND", body = ErrorResponse),
        (status = 409, description = "Vote déjà clos (INVALID_NOMINATION_STATE)", body = ErrorResponse),
    )
)]
pub async fn cancel_nomination(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<NominationParams>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await?;
    votes::cancel_nomination(&mut conn, user.id, params.id, params.nomination_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Ouvre le vote sur une nomination.
#[utoipa::path(
    post, path = "/games/{id}/nominations/{nomination_id}/open-vote", tag = "day",
    security(("bearer_auth" = [])),
    params(
        ("id" = Uuid, Path, description = "UUID du game"),
        ("nomination_id" = Uuid, Path, description = "UUID de la nomination"),
    ),
    responses(
        (status = 204, description = "Vote ouvert"),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 404, description = "NOMINATION_NOT_FOUND", body = ErrorResponse),
        (status = 409, description = "Vote déjà ouvert ou déjà fait", body = ErrorResponse),
    )
)]
pub async fn open_vote(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<NominationParams>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await?;
    votes::open_vote(&mut conn, user.id, params.id, params.nomination_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Vote d'un joueur, définitif. Le vote se clôt tout seul quand tout le monde a répondu.
#[utoipa::path(
    post, path = "/games/{id}/nominations/{nomination_id}/vote", tag = "day",
    security(("bearer_auth" = [])),
    params(
        ("id" = Uuid, Path, description = "UUID du game"),
        ("nomination_id" = Uuid, Path, description = "UUID de la nomination"),
    ),
    request_body = VoteRequest,
    responses(
        (status = 204, description = "Vote enregistré"),
        (status = 403, description = "Conteur, ou mort sans vote fantôme (CANNOT_VOTE)", body = ErrorResponse),
        (status = 404, description = "NOMINATION_NOT_FOUND", body = ErrorResponse),
        (status = 409, description = "Vote clos, ou déjà voté (ALREADY_VOTED)", body = ErrorResponse),
    )
)]
pub async fn vote(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<NominationParams>,
    ValidatedJson(payload): ValidatedJson<VoteRequest>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await?;
    votes::vote(
        &mut conn,
        user.id,
        params.id,
        params.nomination_id,
        payload.is_yes,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Le conteur clôt le vote sans attendre : ceux qui n'ont pas voté comptent contre.
#[utoipa::path(
    post, path = "/games/{id}/nominations/{nomination_id}/close-vote", tag = "day",
    security(("bearer_auth" = [])),
    params(
        ("id" = Uuid, Path, description = "UUID du game"),
        ("nomination_id" = Uuid, Path, description = "UUID de la nomination"),
    ),
    responses(
        (status = 204, description = "Vote clos"),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 404, description = "NOMINATION_NOT_FOUND", body = ErrorResponse),
        (status = 409, description = "Vote non ouvert (INVALID_NOMINATION_STATE)", body = ErrorResponse),
    )
)]
pub async fn close_vote(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<NominationParams>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await?;
    votes::close_vote(&mut conn, user.id, params.id, params.nomination_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Fin du jour : exécution du joueur sur l'échafaud, puis nuit suivante ou victoire du Maire.
#[utoipa::path(
    post, path = "/games/{id}/day/end", tag = "day",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "UUID du game")),
    request_body = EndDayRequest,
    responses(
        (status = 200, body = EndDayResponse),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 409, description = "Hors du jour, ou vote en cours (WRONG_PHASE)", body = ErrorResponse),
    )
)]
pub async fn end_day(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
    ValidatedJson(payload): ValidatedJson<EndDayRequest>,
) -> Result<Json<EndDayResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::end_day(
            &mut conn,
            user.id,
            params.id,
            payload.execute,
            payload.suppress_abilities,
        )
        .await?,
    ))
}

/// Tir du Pourfendeur, annoncé à voix haute et saisi par le conteur. Ne tue que si le tireur est
/// vraiment le Pourfendeur, en état d'agir, n'a pas encore tiré, et vise le Démon ; la cible meurt
/// alors et le jour se termine. Un bluff ne fait rien.
#[utoipa::path(
    post, path = "/games/{id}/day/slay", tag = "day",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "UUID du game")),
    request_body = SlayRequest,
    responses(
        (status = 200, body = SlayResponse),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 404, description = "PLAYER_NOT_FOUND", body = ErrorResponse),
        (status = 409, description = "Hors du jour, ou vote en cours (WRONG_PHASE)", body = ErrorResponse),
    )
)]
pub async fn slay(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
    ValidatedJson(payload): ValidatedJson<SlayRequest>,
) -> Result<Json<SlayResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        slay::slay(&mut conn, user.id, params.id, payload).await?,
    ))
}
