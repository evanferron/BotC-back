//! Seeder des données de référence (scripts et rôles).
//!
//! Usage :
//!   cargo run --bin seed                  scripts et rôles
//!   cargo run --bin seed -- --dev-users   + comptes de test (conteur, joueur1 à joueur15)
//!
//! Lit la configuration (`.env`), applique les migrations en attente puis insère ou met à jour
//! les scripts de `data/scripts/`. Idempotent : peut être relancé sans risque.
//!
//! Le serveur synchronise déjà scripts et rôles au démarrage ; ce binaire sert surtout à
//! `--dev-users` ou à resynchroniser la base sans relancer le serveur.

use std::process::ExitCode;

use botc::app::telemetry;
use botc::config::Config;
use botc::{db, seed};
use diesel_async::{AsyncConnection, AsyncPgConnection};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

#[tokio::main]
async fn main() -> ExitCode {
    dotenvy::dotenv().ok();
    let config = match Config::from_env() {
        Ok(config) => config,
        Err(err) => {
            eprintln!("{err}");
            return ExitCode::FAILURE;
        }
    };
    telemetry::init(config.server.environment);

    match run(&config).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            tracing::error!(error = %err, "Seed failed");
            ExitCode::FAILURE
        }
    }
}

async fn run(config: &Config) -> Result<(), BoxError> {
    let with_dev_users = std::env::args().any(|arg| arg == "--dev-users");
    if with_dev_users && config.server.environment.is_production() {
        return Err("--dev-users est refusé quand ENVIRONMENT=production".into());
    }

    // Le seeder a besoin des tables : on s'assure que le schéma est à jour.
    db::run_migrations(&config.database.url).await?;

    let mut conn = AsyncPgConnection::establish(&config.database.url).await?;
    let report = seed::seed_reference_data(&mut conn).await?;
    tracing::info!(
        scripts = report.scripts,
        roles = report.roles,
        "Reference data inserted or updated"
    );

    if with_dev_users {
        let created = seed::seed_dev_users(&mut conn).await?;
        tracing::info!(
            created,
            pseudos = "conteur, joueur1 à joueur15",
            password = seed::DEV_USERS_PASSWORD,
            "Dev accounts ready"
        );
    }
    Ok(())
}
