use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use validator::Validate;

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

#[derive(Serialize, ToSchema)]
pub struct LoginResponse {
    pub access_token: String,
    /// Durée de vie de l'access token en secondes
    pub expires_in: u32,
    pub token_type: String,
}

// ---------------------------------------------------------------------------
// Refresh
// ---------------------------------------------------------------------------

#[derive(Serialize, ToSchema)]
pub struct RefreshResponse {
    pub access_token: String,
    pub expires_in: u32,
    pub token_type: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use validator::Validate;

    #[test]
    fn test_register_valid() {
        let req = RegisterRequest {
            pseudo: "NayvOp".to_string(),
            password: "securepass".to_string(),
        };
        assert!(req.validate().is_ok());
    }

    #[test]
    fn test_register_pseudo_too_short() {
        let req = RegisterRequest {
            pseudo: "no".to_string(),
            password: "securepass".to_string(),
        };
        assert!(req.validate().is_err());
    }

    #[test]
    fn test_register_password_too_short() {
        let req = RegisterRequest {
            pseudo: "NayvOp".to_string(),
            password: "short".to_string(),
        };
        assert!(req.validate().is_err());
    }
}
