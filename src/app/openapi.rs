//! Informations générales de la documentation OpenAPI.
//!
//! Les routes et schémas ne sont **pas** listés ici : chaque module les déclare via
//! `utoipa_axum` (`OpenApiRouter::routes(routes!(...))`) et ils sont collectés automatiquement.

use utoipa::Modify;
use utoipa::OpenApi;
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};

#[derive(OpenApi)]
#[openapi(
    tags(
        (name = "health", description = "Vérification de l'état du serveur"),
        (name = "auth",   description = "Authentification et gestion des tokens"),
        (name = "users",  description = "Gestion des utilisateurs"),
        (name = "games",  description = "Parties, lobby et distribution des rôles"),
        (name = "night",  description = "Nuit, messages du conteur et rôles du script"),
        (name = "day",    description = "Jour : conseil, nominations, votes et fin du jour"),
        (name = "grimoire", description = "Grimoire du conteur : état complet des joueurs, corrections et ordre de la table"),
        (name = "composition", description = "Composition choisie par le conteur pendant le lobby"),
        (name = "journal", description = "Journal du conteur et annulation de ses actions"),
        (name = "table",  description = "Table en cours de partie : pause, conteur qui passe la main, fermeture"),
        (name = "end",    description = "Fin de partie et rôles révélés"),
        (name = "scripts", description = "Catalogue des scripts et de leurs rôles"),
        (name = "realtime", description = "WebSocket : signale aux écrans d'une partie qu'elle a changé"),
    ),
    info(
        title = env!("CARGO_PKG_NAME"),
        version = env!("CARGO_PKG_VERSION"),
        description = "API de la PWA compagnon de Blood on the Clocktower — Axum + Diesel + PostgreSQL",
    ),
    modifiers(&SecurityAddon),
)]
pub struct ApiDoc;

/// Ajoute le schéma Bearer JWT à la doc Swagger.
pub struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "bearer_auth",
            SecurityScheme::Http(
                HttpBuilder::new()
                    .scheme(HttpAuthScheme::Bearer)
                    .bearer_format("JWT")
                    .build(),
            ),
        );
    }
}

// ─── Tests unitaires pour la documentation OpenAPI ─────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    // ─── Helper ─────────────────────────────────────────────────────────────

    fn build_doc() -> utoipa::openapi::OpenApi {
        crate::app::openapi_doc()
    }

    // ─── Tags ────────────────────────────────────────────────────────────────

    #[test]
    fn test_openapi_tags_present() {
        let doc = build_doc();
        let tags: Vec<&str> = doc
            .tags
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(|t| t.name.as_str())
            .collect();

        assert!(tags.contains(&"health"), "tag 'health' manquant");
        assert!(tags.contains(&"auth"), "tag 'auth' manquant");
        assert!(tags.contains(&"users"), "tag 'users' manquant");
        assert!(tags.contains(&"games"), "tag 'games' manquant");
        assert!(tags.contains(&"night"), "tag 'night' manquant");
        assert!(tags.contains(&"scripts"), "tag 'scripts' manquant");
    }

    // ─── Paths ───────────────────────────────────────────────────────────────

    #[test]
    fn test_openapi_health_paths_exist() {
        let doc = build_doc();
        for path in ["/api/health/live", "/api/health/ready"] {
            assert!(doc.paths.paths.contains_key(path), "{path} manquant");
        }
    }

    #[test]
    fn test_openapi_auth_paths_exist() {
        let doc = build_doc();
        let paths = &doc.paths.paths;
        assert!(
            paths.contains_key("/api/auth/register"),
            "/api/auth/register manquant"
        );
        assert!(
            paths.contains_key("/api/auth/login"),
            "/api/auth/login manquant"
        );
        assert!(
            paths.contains_key("/api/auth/refresh"),
            "/api/auth/refresh manquant"
        );
    }

    #[test]
    fn test_openapi_game_paths_exist() {
        let doc = build_doc();
        let paths = &doc.paths.paths;
        for path in [
            "/api/games",
            "/api/games/join",
            "/api/games/{id}",
            "/api/games/{id}/cards/{position}/pick",
            "/api/games/{id}/night",
            "/api/games/{id}/night/prompt/respond",
            "/api/games/{id}/roles",
            "/api/games/{id}/day",
            "/api/games/{id}/day/end",
            "/api/games/{id}/day/slay",
            "/api/games/{id}/nominations",
            "/api/games/{id}/nominations/{nomination_id}/vote",
            "/api/games/{id}/grimoire",
            "/api/games/{id}/players/{player_id}/state",
            "/api/games/{id}/seats",
            "/api/games/{id}/composition",
            "/api/games/{id}/composition/suggestions",
            "/api/games/{id}/composition/draw",
            "/api/games/{id}/end",
            "/api/games/{id}/summary",
            "/api/games/{id}/journal",
            "/api/games/{id}/undo",
        ] {
            assert!(paths.contains_key(path), "{path} manquant");
        }
    }

    #[test]
    fn test_openapi_script_paths_exist() {
        let doc = build_doc();
        for path in ["/api/scripts", "/api/scripts/{id}"] {
            assert!(doc.paths.paths.contains_key(path), "{path} manquant");
        }
    }

    // ─── Schemas ─────────────────────────────────────────────────────────────

    #[test]
    fn test_openapi_schemas_present() {
        let doc = build_doc();
        let schemas = &doc
            .components
            .as_ref()
            .expect("components should be set")
            .schemas;

        let expected = [
            "ErrorResponse",
            "ErrorCode",
            "PaginatedResponse_GameResponse",
            "PaginatedResponse_UserResponse",
            "RegisterResponse",
            "HealthResponse",
            "RegisterRequest",
            "LoginRequest",
            "TokenResponse",
            "UserResponse",
            "UpdateUserRequest",
            "GameResponse",
            "CreateGameRequest",
            "JoinGameRequest",
            "JoinGameResponse",
            "PickCardResponse",
            "NightResponse",
            "NightPromptResponse",
            "MessageResponse",
            "GameStatus",
            "ScriptResponse",
            "ScriptDetailResponse",
            "ScriptRoleResponse",
        ];

        for name in &expected {
            assert!(schemas.contains_key(*name), "schema '{}' manquant", name);
        }
    }

    // ─── SecurityAddon ───────────────────────────────────────────────────────

    #[test]
    fn test_security_addon_adds_bearer_scheme() {
        let mut doc = utoipa::openapi::OpenApiBuilder::new()
            .info(utoipa::openapi::InfoBuilder::new().title("test").build())
            .build();

        SecurityAddon.modify(&mut doc);

        let schemes = &doc
            .components
            .as_ref()
            .expect("components should exist after modify")
            .security_schemes;

        assert!(
            schemes.contains_key("bearer_auth"),
            "bearer_auth scheme manquant"
        );
    }

    #[test]
    fn test_security_addon_scheme_is_http_bearer() {
        use utoipa::openapi::RefOr;
        use utoipa::openapi::security::SecurityScheme;

        let mut doc = utoipa::openapi::OpenApiBuilder::new()
            .info(utoipa::openapi::InfoBuilder::new().title("test").build())
            .build();

        SecurityAddon.modify(&mut doc);

        let scheme = doc
            .components
            .as_ref()
            .unwrap()
            .security_schemes
            .get("bearer_auth")
            .unwrap();

        assert!(
            matches!(scheme, RefOr::T(SecurityScheme::Http(_))),
            "le schéma devrait être Http"
        );
    }

    #[test]
    fn test_security_addon_idempotent() {
        // Appeler modify deux fois ne doit pas dupliquer ni écraser le schéma
        let mut doc = utoipa::openapi::OpenApiBuilder::new()
            .info(utoipa::openapi::InfoBuilder::new().title("test").build())
            .build();

        SecurityAddon.modify(&mut doc);
        SecurityAddon.modify(&mut doc);

        let count = doc.components.as_ref().unwrap().security_schemes.len();

        assert_eq!(count, 1, "modify deux fois ne doit pas créer de doublon");
    }

    #[test]
    fn test_openapi_doc_is_serializable() {
        // Vérifie que le doc entier peut être sérialisé en JSON valide
        let doc = build_doc();
        let json = serde_json::to_string(&doc);
        assert!(
            json.is_ok(),
            "le doc OpenAPI doit être sérialisable en JSON"
        );
    }
}
