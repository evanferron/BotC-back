use app::infra::config::Config;
use app::infra::state::AppState;
use app::{core::middlewares::rate_limit::RateLimitStore, launch::router::create_router};
use axum::Router;
use diesel::Connection;
use diesel::pg::PgConnection;
use diesel_async::AsyncPgConnection;
use diesel_async::pooled_connection::AsyncDieselConnectionManager;
use diesel_async::pooled_connection::bb8::Pool;
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};
use tokio::sync::OnceCell;

use std::sync::{Arc, Mutex};

static DB_LOCK: Mutex<()> = Mutex::new(());
const MIGRATIONS: EmbeddedMigrations = embed_migrations!("./migrations");

static TEST_APP: OnceCell<Router> = OnceCell::const_new();

pub async fn get_test_app() -> &'static Router {
    TEST_APP
        .get_or_init(|| async { build_test_app().await })
        .await
}

// ---------------------------------------------------------------------------
// DB helpers
// ---------------------------------------------------------------------------

pub fn test_db_url() -> String {
    dotenvy::dotenv().ok();
    std::env::var("DATABASE_TEST_URL")
        .expect("DATABASE_TEST_URL must be set to run integration tests")
}

pub async fn test_pool() -> Pool<AsyncPgConnection> {
    let db_url = test_db_url();
    let manager = AsyncDieselConnectionManager::<AsyncPgConnection>::new(&db_url);
    Pool::builder()
        .max_size(5)
        .build(manager)
        .await
        .expect("Failed to create test pool")
}

pub fn reset_db() {
    let _guard = DB_LOCK.lock().unwrap_or_else(|e| e.into_inner());

    let db_url = test_db_url();
    let mut conn =
        PgConnection::establish(&db_url).expect("Failed to connect to test DB for reset");

    conn.revert_all_migrations(MIGRATIONS)
        .expect("Failed to revert migrations");

    conn.run_pending_migrations(MIGRATIONS)
        .expect("Failed to run migrations on test DB");

    // Données de référence (scripts, rôles), comme `cargo run --bin seed`
    app::seed::seed_reference_data(&mut conn).expect("Failed to seed test DB");
}

/// Vide les données créées par les scénarios (comptes, parties et tout ce qui en dépend)
/// sans rejouer les migrations.
///
/// À préférer à `reset_db` entre deux scénarios qui touchent aux enums Postgres :
/// rejouer les migrations recrée les types (`game_status`…) avec de nouveaux OID, alors que
/// les connexions du pool de test, partagé, gardent les anciens en cache (erreur 500).
/// Les données de référence (scripts, compositions) sont conservées.
pub fn clean_db() {
    use diesel::RunQueryDsl;

    let _guard = DB_LOCK.lock().unwrap_or_else(|e| e.into_inner());

    let db_url = test_db_url();
    let mut conn =
        PgConnection::establish(&db_url).expect("Failed to connect to test DB for cleanup");

    diesel::sql_query("TRUNCATE users, games CASCADE")
        .execute(&mut conn)
        .expect("Failed to clean test DB");
}

pub fn test_config() -> Config {
    dotenvy::dotenv().ok();
    Config::from_env().expect("Failed to load test config")
}

// ---------------------------------------------------------------------------
// App builder — monte le router complet pour les tests e2e
// ---------------------------------------------------------------------------

/// Construit l'AppState et le Router complet identiques à la prod.
/// Utilisé avec `axum_test::TestClient` pour simuler de vraies requêtes HTTP.
pub async fn build_test_app() -> Router {
    let config = test_config();
    let pool = test_pool().await;

    let state = AppState {
        pool,
        config: Arc::new(config),
        rate_limit: RateLimitStore::new(1000, 1000), // limites hautes pour ne pas bloquer les tests
    };

    // Monte le même router que le serveur réel
    Router::new().nest("/api", create_router(state))
}

// ---------------------------------------------------------------------------
// Seed helpers
// ---------------------------------------------------------------------------

/// Crée un utilisateur et retourne son access token JWT.
/// Pratique pour les tests de routes protégées.
pub async fn seed_user_and_login(app: &Router, pseudo: &str, password: &str) -> String {
    use axum::{
        body::Body,
        http::{Request, header},
    };
    use tower::ServiceExt;

    // Register
    let register_body = serde_json::json!({
        "pseudo": pseudo,
        "password": password,
    });

    app.clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/register")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(register_body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    // Login
    let login_body = serde_json::json!({
        "pseudo": pseudo,
        "password": password,
    });

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(login_body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    json["access_token"].as_str().unwrap().to_string()
}
