use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use crate::db::user::model::User;

// ---------------------------------------------------------------------------
// Register
// ---------------------------------------------------------------------------

#[derive(Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct RegisterRequest {
    /// Pseudo unique de l'utilisateur, affiché aux autres joueurs
    #[schema(example = "Evan")]
    #[validate(length(
        min = 5,
        max = 50,
        message = "Pseudo must be between 5 and 50 characters"
    ))]
    pub pseudo: String,

    /// Mot de passe en clair (haché côté service)
    #[schema(example = "S3cur3P@ssword")]
    #[validate(length(
        min = 8,
        max = 100,
        message = "Password must be between 8 and 100 characters"
    ))]
    pub password: String,
}

/// Utilisateur créé — ne contient jamais le hash du mot de passe.
#[derive(Debug, Serialize, ToSchema)]
pub struct RegisterResponse {
    pub id: Uuid,
    pub pseudo: String,
    pub created_at: DateTime<Utc>,
}

impl From<User> for RegisterResponse {
    fn from(user: User) -> Self {
        Self {
            id: user.id,
            pseudo: user.pseudo,
            created_at: user.created_at,
        }
    }
}

// ---------------------------------------------------------------------------
// Login
// ---------------------------------------------------------------------------

#[derive(Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct LoginRequest {
    #[schema(example = "Evan")]
    #[validate(length(min = 1, message = "Pseudo is required"))]
    pub pseudo: String,

    #[schema(example = "S3cur3P@ssword")]
    #[validate(length(min = 1, message = "Password is required"))]
    pub password: String,
}

// ---------------------------------------------------------------------------
// Tokens (réponse de login et de refresh)
// ---------------------------------------------------------------------------

/// Access token renvoyé par login et refresh. Le refresh token est posé dans un cookie HttpOnly.
#[derive(Serialize, ToSchema)]
pub struct TokenResponse {
    pub access_token: String,
    /// Durée de vie de l'access token en secondes
    pub expires_in: u32,
    /// Toujours `Bearer`
    pub token_type: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use validator::Validate;

    fn register(pseudo: &str, password: &str) -> RegisterRequest {
        RegisterRequest {
            pseudo: pseudo.to_string(),
            password: password.to_string(),
        }
    }

    #[test]
    fn test_register_valid() {
        assert!(register("NayvOp", "securepass").validate().is_ok());
    }

    #[test]
    fn test_register_pseudo_too_short() {
        assert!(register("no", "securepass").validate().is_err());
    }

    #[test]
    fn test_register_password_too_short() {
        assert!(register("NayvOp", "short").validate().is_err());
    }
}
