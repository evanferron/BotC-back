use axum::{Json, extract::State, http::StatusCode};

use crate::common::error::{ApiError, ErrorCode, ErrorResponse};
use crate::common::extract::{AuthUser, ValidatedJson, ValidatedPath, ValidatedQuery};
use crate::common::pagination::{PaginatedResponse, PaginationParams, PaginationQuery};
use crate::common::state::AppState;
use crate::modules::game::dto::{
    CreateGameRequest, DistributionResponse, GameResponse, JoinGameRequest, JoinGameResponse,
    PickCardRequest, PickCardResponse, PlayerResponse, UpdateGameRequest,
};
use crate::modules::game::params::{GameCardParams, GameIdParams, GamePlayerParams};
use crate::modules::game::service;

/// Parties dont le compte est membre (conteur ou joueur), les plus récentes d'abord.
#[utoipa::path(
    get, path = "/games", tag = "games",
    security(("bearer_auth" = [])),
    params(PaginationQuery),
    responses(
        (status = 200, body = PaginatedResponse<GameResponse>),
        (status = 400, description = "Paramètres de pagination invalides", body = ErrorResponse),
        (status = 401, body = ErrorResponse),
    )
)]
pub async fn get_all(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedQuery(query): ValidatedQuery<PaginationQuery>,
) -> Result<Json<PaginatedResponse<GameResponse>>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::get_all_by_user(&mut conn, user.id, PaginationParams::from(query)).await?,
    ))
}

/// Partie réservée à ses membres (conteur ou joueur) : 404 pour les autres.
#[utoipa::path(
    get, path = "/games/{id}", tag = "games",
    security(("bearer_auth" = [])),
    params(("id" = uuid::Uuid, Path, description = "UUID du game")),
    responses(
        (status = 200, body = GameResponse),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn get_by_id(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<Json<GameResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::get_by_id(&mut conn, user.id, params.id).await?,
    ))
}

#[utoipa::path(
    post, path = "/games", tag = "games",
    security(("bearer_auth" = [])),
    request_body = CreateGameRequest,
    responses(
        (status = 201, body = GameResponse),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 422, description = "Données invalides (VALIDATION_FAILED)", body = ErrorResponse),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedJson(payload): ValidatedJson<CreateGameRequest>,
) -> Result<(StatusCode, Json<GameResponse>), ApiError> {
    let mut conn = state.pool.get().await?;
    let item = service::create(&mut conn, user.id, payload).await?;
    Ok((StatusCode::CREATED, Json(item)))
}

#[utoipa::path(
    put, path = "/games/{id}", tag = "games",
    security(("bearer_auth" = [])),
    params(("id" = uuid::Uuid, Path, description = "UUID du game")),
    request_body = UpdateGameRequest,
    responses(
        (status = 200, body = GameResponse),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 422, description = "Données invalides (VALIDATION_FAILED)", body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
    ValidatedJson(payload): ValidatedJson<UpdateGameRequest>,
) -> Result<Json<GameResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::update(&mut conn, user.id, params.id, payload).await?,
    ))
}

#[utoipa::path(
    delete, path = "/games/{id}", tag = "games",
    security(("bearer_auth" = [])),
    params(("id" = uuid::Uuid, Path, description = "UUID du game")),
    responses(
        (status = 204, description = "Game supprimé"),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn delete(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await?;
    service::delete(&mut conn, user.id, params.id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Lobby
// ---------------------------------------------------------------------------

/// Rejoint une partie avec son code. Idempotent : un joueur déjà inscrit retrouve sa place.
#[utoipa::path(
    post, path = "/games/join", tag = "games",
    security(("bearer_auth" = [])),
    request_body = JoinGameRequest,
    responses(
        (status = 200, description = "Partie rejointe (ou déjà rejointe)", body = JoinGameResponse),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 422, description = "Données invalides (VALIDATION_FAILED)", body = ErrorResponse),
        (status = 404, description = "Aucune partie avec ce code", body = ErrorResponse),
        (status = 409, description = "Partie lancée, pleine, ou conteur de la partie", body = ErrorResponse),
    )
)]
pub async fn join(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedJson(payload): ValidatedJson<JoinGameRequest>,
) -> Result<Json<JoinGameResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(service::join(&mut conn, user.id, payload).await?))
}

/// Joueurs de la partie, dans l'ordre d'arrivée (vue publique, sans rôle).
#[utoipa::path(
    get, path = "/games/{id}/players", tag = "games",
    security(("bearer_auth" = [])),
    params(("id" = uuid::Uuid, Path, description = "UUID du game")),
    responses(
        (status = 200, body = Vec<PlayerResponse>),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn get_players(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<Json<Vec<PlayerResponse>>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::get_players(&mut conn, user.id, params.id).await?,
    ))
}

/// Le joueur connecté quitte la partie (avant son lancement uniquement).
#[utoipa::path(
    post, path = "/games/{id}/leave", tag = "games",
    security(("bearer_auth" = [])),
    params(("id" = uuid::Uuid, Path, description = "UUID du game")),
    responses(
        (status = 204, description = "Partie quittée"),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, description = "Partie lancée, ou conteur de la partie", body = ErrorResponse),
    )
)]
pub async fn leave(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await?;
    service::leave(&mut conn, user.id, params.id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Le conteur exclut un joueur (avant le lancement uniquement).
#[utoipa::path(
    delete, path = "/games/{id}/players/{player_id}", tag = "games",
    security(("bearer_auth" = [])),
    params(
        ("id" = uuid::Uuid, Path, description = "UUID du game"),
        ("player_id" = uuid::Uuid, Path, description = "UUID du joueur"),
    ),
    responses(
        (status = 204, description = "Joueur exclu"),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, description = "Partie déjà lancée", body = ErrorResponse),
    )
)]
pub async fn kick_player(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GamePlayerParams>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await?;
    service::kick_player(&mut conn, user.id, params.id, params.player_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Lancement et distribution
// ---------------------------------------------------------------------------

/// Le conteur lance la partie : passage en distribution.
/// Sans composition choisie, une composition par défaut est tirée.
#[utoipa::path(
    post, path = "/games/{id}/start", tag = "games",
    security(("bearer_auth" = [])),
    params(("id" = uuid::Uuid, Path, description = "UUID du game")),
    responses(
        (status = 200, body = GameResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, description = "Table incomplète ou partie déjà lancée", body = ErrorResponse),
    )
)]
pub async fn start(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<Json<GameResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(service::start(&mut conn, user.id, params.id).await?))
}

/// Cartes de la distribution : positions et disponibilité, rôles inclus pour le conteur seulement.
#[utoipa::path(
    get, path = "/games/{id}/cards", tag = "games",
    security(("bearer_auth" = [])),
    params(("id" = uuid::Uuid, Path, description = "UUID du game")),
    responses(
        (status = 200, body = DistributionResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn get_cards(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<Json<DistributionResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::get_cards(&mut conn, user.id, params.id).await?,
    ))
}

/// Choisit une carte face cachée. Le joueur dont c'est le tour envoie `{}` ;
/// le conteur peut choisir à sa place avec `{ "player_id": … }`.
#[utoipa::path(
    post, path = "/games/{id}/cards/{position}/pick", tag = "games",
    security(("bearer_auth" = [])),
    params(
        ("id" = uuid::Uuid, Path, description = "UUID du game"),
        ("position" = i32, Path, description = "Position de la carte"),
    ),
    request_body = PickCardRequest,
    responses(
        (status = 200, body = PickCardResponse),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 422, description = "Données invalides (VALIDATION_FAILED)", body = ErrorResponse),
        (status = 403, description = "Pas le tour de ce joueur", body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, description = "Carte déjà prise ou partie hors distribution", body = ErrorResponse),
    )
)]
pub async fn pick_card(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameCardParams>,
    ValidatedJson(payload): ValidatedJson<PickCardRequest>,
) -> Result<Json<PickCardResponse>, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::pick_card(&mut conn, user.id, params.id, params.position, payload).await?,
    ))
}

/// Développement uniquement (404 `ROUTE_NOT_FOUND` en production) : complète la table avec les
/// comptes de test `joueur1` à `joueur15`.
#[utoipa::path(
    post, path = "/games/{id}/dev/fill", tag = "games",
    security(("bearer_auth" = [])),
    params(("id" = uuid::Uuid, Path, description = "UUID du game")),
    responses(
        (status = 200, body = Vec<PlayerResponse>),
        (status = 401, body = ErrorResponse),
        (status = 403, description = "Réservé au conteur", body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, description = "Partie déjà lancée", body = ErrorResponse),
    )
)]
pub async fn dev_fill(
    State(state): State<AppState>,
    user: AuthUser,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<Json<Vec<PlayerResponse>>, ApiError> {
    if state.config.server.environment.is_production() {
        return Err(ErrorCode::RouteNotFound.into());
    }
    let mut conn = state.pool.get().await?;
    Ok(Json(
        service::dev_fill(&mut conn, user.id, params.id).await?,
    ))
}
