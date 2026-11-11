use axum::{Extension, Json, extract::State, http::StatusCode};

use crate::core::errors::{ApiError, ErrorResponse};
use crate::core::repository::PaginationParams;
use crate::core::validator::{ValidatedJson, ValidatedPath, ValidatedQuery};
use crate::infra::state::AppState;
use crate::modules::auth::helpers::Claims;
use crate::modules::game::dto::{
    CreateGameRequest, DistributionResponse, GameResponse, JoinGameRequest, JoinGameResponse,
    PickCardRequest, PickCardResponse, PlayerResponse, UpdateGameRequest,
};
use crate::modules::game::params::{GameCardParams, GameIdParams, GamePlayerParams, GameQuery};
use crate::modules::game::service;

#[utoipa::path(
    get, path = "/api/games", tag = "games",
    security(("bearer_auth" = [])),
    params(
        ("page" = Option<i64>, Query, description = "Numéro de page (défaut: 1)"),
        ("per_page" = Option<i64>, Query, description = "Éléments par page (défaut: 20, max: 100)"),
    ),
    responses(
        (status = 200, body = Vec<GameResponse>),
        (status = 401, body = ErrorResponse),
    )
)]
pub async fn get_all(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    ValidatedQuery(query): ValidatedQuery<GameQuery>,
) -> Result<Json<Vec<GameResponse>>, ApiError> {
    let params = PaginationParams::new(query.page.unwrap_or(1), query.per_page.unwrap_or(20));
    let mut conn = state.pool.get().await.map_err(ApiError::from)?;
    Ok(Json(
        service::get_all_by_user(&mut conn, claims.sub, params).await?,
    ))
}

/// Partie réservée à ses membres (conteur ou joueur) : 404 pour les autres.
#[utoipa::path(
    get, path = "/api/games/{id}", tag = "games",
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
    Extension(claims): Extension<Claims>,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<Json<GameResponse>, ApiError> {
    let mut conn = state.pool.get().await.map_err(ApiError::from)?;
    Ok(Json(
        service::get_by_id(&mut conn, params.id, claims.sub).await?,
    ))
}

#[utoipa::path(
    post, path = "/api/games", tag = "games",
    security(("bearer_auth" = [])),
    request_body = CreateGameRequest,
    responses(
        (status = 201, body = GameResponse),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    ValidatedJson(payload): ValidatedJson<CreateGameRequest>,
) -> Result<(StatusCode, Json<GameResponse>), ApiError> {
    let mut conn = state.pool.get().await.map_err(ApiError::from)?;
    let item = service::create(&mut conn, claims.sub, payload).await?;
    Ok((StatusCode::CREATED, Json(item)))
}

#[utoipa::path(
    put, path = "/api/games/{id}", tag = "games",
    security(("bearer_auth" = [])),
    params(("id" = uuid::Uuid, Path, description = "UUID du game")),
    request_body = UpdateGameRequest,
    responses(
        (status = 200, body = GameResponse),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
    ValidatedJson(payload): ValidatedJson<UpdateGameRequest>,
) -> Result<Json<GameResponse>, ApiError> {
    let mut conn = state.pool.get().await.map_err(ApiError::from)?;
    Ok(Json(
        service::update(&mut conn, params.id, claims.sub, payload).await?,
    ))
}

#[utoipa::path(
    delete, path = "/api/games/{id}", tag = "games",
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
    Extension(claims): Extension<Claims>,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await.map_err(ApiError::from)?;
    service::delete(&mut conn, params.id, claims.sub).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Lobby
// ---------------------------------------------------------------------------

/// Rejoint une partie avec son code. Idempotent : un joueur déjà inscrit retrouve sa place.
#[utoipa::path(
    post, path = "/api/games/join", tag = "games",
    security(("bearer_auth" = [])),
    request_body = JoinGameRequest,
    responses(
        (status = 200, description = "Partie rejointe (ou déjà rejointe)", body = JoinGameResponse),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, description = "Aucune partie avec ce code", body = ErrorResponse),
        (status = 409, description = "Partie lancée, pleine, ou conteur de la partie", body = ErrorResponse),
    )
)]
pub async fn join(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    ValidatedJson(payload): ValidatedJson<JoinGameRequest>,
) -> Result<Json<JoinGameResponse>, ApiError> {
    let mut conn = state.pool.get().await.map_err(ApiError::from)?;
    Ok(Json(service::join(&mut conn, claims.sub, payload).await?))
}

/// Joueurs de la partie, dans l'ordre d'arrivée (vue publique, sans rôle).
#[utoipa::path(
    get, path = "/api/games/{id}/players", tag = "games",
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
    Extension(claims): Extension<Claims>,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<Json<Vec<PlayerResponse>>, ApiError> {
    let mut conn = state.pool.get().await.map_err(ApiError::from)?;
    Ok(Json(
        service::get_players(&mut conn, params.id, claims.sub).await?,
    ))
}

/// Le joueur connecté quitte la partie (avant son lancement uniquement).
#[utoipa::path(
    post, path = "/api/games/{id}/leave", tag = "games",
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
    Extension(claims): Extension<Claims>,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await.map_err(ApiError::from)?;
    service::leave(&mut conn, params.id, claims.sub).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Le conteur exclut un joueur (avant le lancement uniquement).
#[utoipa::path(
    delete, path = "/api/games/{id}/players/{player_id}", tag = "games",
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
    Extension(claims): Extension<Claims>,
    ValidatedPath(params): ValidatedPath<GamePlayerParams>,
) -> Result<StatusCode, ApiError> {
    let mut conn = state.pool.get().await.map_err(ApiError::from)?;
    service::kick_player(&mut conn, params.id, params.player_id, claims.sub).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Lancement et distribution
// ---------------------------------------------------------------------------

/// Le conteur lance la partie : passage en distribution.
/// Sans composition choisie, une composition par défaut est tirée.
#[utoipa::path(
    post, path = "/api/games/{id}/start", tag = "games",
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
    Extension(claims): Extension<Claims>,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<Json<GameResponse>, ApiError> {
    let mut conn = state.pool.get().await.map_err(ApiError::from)?;
    Ok(Json(
        service::start(&mut conn, params.id, claims.sub).await?,
    ))
}

/// Cartes de la distribution : positions et disponibilité, rôles inclus pour le conteur seulement.
#[utoipa::path(
    get, path = "/api/games/{id}/cards", tag = "games",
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
    Extension(claims): Extension<Claims>,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<Json<DistributionResponse>, ApiError> {
    let mut conn = state.pool.get().await.map_err(ApiError::from)?;
    Ok(Json(
        service::get_cards(&mut conn, params.id, claims.sub).await?,
    ))
}

/// Choisit une carte face cachée. Le joueur dont c'est le tour envoie `{}` ;
/// le conteur peut choisir à sa place avec `{ "player_id": … }`.
#[utoipa::path(
    post, path = "/api/games/{id}/cards/{position}/pick", tag = "games",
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
        (status = 403, description = "Pas le tour de ce joueur", body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, description = "Carte déjà prise ou partie hors distribution", body = ErrorResponse),
    )
)]
pub async fn pick_card(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    ValidatedPath(params): ValidatedPath<GameCardParams>,
    ValidatedJson(payload): ValidatedJson<PickCardRequest>,
) -> Result<Json<PickCardResponse>, ApiError> {
    let mut conn = state.pool.get().await.map_err(ApiError::from)?;
    Ok(Json(
        service::pick_card(&mut conn, params.id, params.position, claims.sub, payload).await?,
    ))
}

/// Développement uniquement (route absente en production) : complète la table avec les comptes
/// de test `joueur1` à `joueur15`.
#[utoipa::path(
    post, path = "/api/games/{id}/dev/fill", tag = "games",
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
    Extension(claims): Extension<Claims>,
    ValidatedPath(params): ValidatedPath<GameIdParams>,
) -> Result<Json<Vec<PlayerResponse>>, ApiError> {
    let mut conn = state.pool.get().await.map_err(ApiError::from)?;
    Ok(Json(
        service::dev_fill(&mut conn, params.id, claims.sub).await?,
    ))
}
