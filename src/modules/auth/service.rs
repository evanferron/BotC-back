use diesel_async::AsyncPgConnection;
use uuid::Uuid;

use crate::common::error::{ApiError, ErrorCode};
use crate::common::jwt::{create_token, verify_token};
use crate::common::password::{hash_password, verify_password};
use crate::config::Config;
use crate::db::repository::prelude::*;
use crate::db::user::model::NewUser;
use crate::db::user::repository::{UserRepository, pseudo_conflict};
use crate::modules::auth::dto::{LoginRequest, RegisterRequest, RegisterResponse, TokenResponse};

// ---------------------------------------------------------------------------
// Register
// ---------------------------------------------------------------------------

pub async fn register(
    conn: &mut AsyncPgConnection,
    payload: RegisterRequest,
) -> Result<RegisterResponse, ApiError> {
    if UserRepository::find_by_pseudo(conn, &payload.pseudo)
        .await?
        .is_some()
    {
        return Err(ErrorCode::PseudoAlreadyUsed.into());
    }

    let hashed_password = hash_password(&payload.password).await?;
    let new_user = NewUser {
        id: Uuid::new_v4(),
        pseudo: payload.pseudo,
        password: hashed_password,
    };
    // Deux inscriptions simultanées au même pseudo : l'index unique tranche
    let user = UserRepository::create(conn, new_user)
        .await
        .map_err(pseudo_conflict)?;
    Ok(RegisterResponse::from(user))
}

// ---------------------------------------------------------------------------
// Login
// ---------------------------------------------------------------------------

/// Retourne l'access token ET le refresh token séparément.
/// Le handler place le refresh token dans un cookie HttpOnly.
pub async fn login(
    conn: &mut AsyncPgConnection,
    config: &Config,
    payload: LoginRequest,
) -> Result<(TokenResponse, String), ApiError> {
    let user = UserRepository::find_by_pseudo(conn, &payload.pseudo)
        .await?
        .ok_or(ErrorCode::InvalidCredentials)?;

    if !verify_password(&payload.password, &user.password).await? {
        return Err(ErrorCode::InvalidCredentials.into());
    }

    issue_tokens(config, user.id)
}

// ---------------------------------------------------------------------------
// Refresh
// ---------------------------------------------------------------------------

/// Vérifie le refresh token et retourne un nouvel access token + un nouveau refresh token.
/// L'ancien refresh token n'est pas révoqué : il reste valide jusqu'à son expiration.
/// Un compte supprimé ne peut plus obtenir de token (`INVALID_TOKEN`).
pub async fn refresh(
    conn: &mut AsyncPgConnection,
    config: &Config,
    refresh_token: &str,
) -> Result<(TokenResponse, String), ApiError> {
    let claims = verify_token(refresh_token, &config.jwt.refresh_secret)?;
    if !UserRepository::exists(conn, claims.sub).await? {
        return Err(ApiError::new(ErrorCode::InvalidToken).with_detail("User no longer exists"));
    }
    issue_tokens(config, claims.sub)
}

/// Crée un access token (réponse) et un refresh token (cookie) pour l'utilisateur.
fn issue_tokens(config: &Config, user_id: Uuid) -> Result<(TokenResponse, String), ApiError> {
    let access_token = create_token(user_id, &config.jwt.secret, config.jwt.expiration)?;
    let refresh_token = create_token(
        user_id,
        &config.jwt.refresh_secret,
        config.jwt.refresh_expiration,
    )?;

    Ok((
        TokenResponse {
            access_token,
            expires_in: config.jwt.expiration,
            token_type: "Bearer".to_string(),
        },
        refresh_token,
    ))
}
