//! Seeder des données de référence (scripts et rôles).
//!
//! Usage :
//!   cargo run --bin seed                  scripts et rôles
//!   cargo run --bin seed -- --dev-users   + comptes de test (conteur, joueur1 à joueur15)
//!
//! Lit `DATABASE_URL` (ou le `.env`), applique les migrations en attente puis insère ou met à jour
//! les scripts de `data/scripts/`. Idempotent : peut être relancé sans risque.
//!
//! Le serveur synchronise déjà scripts et rôles au démarrage ; ce binaire sert surtout à
//! `--dev-users` ou à resynchroniser la base sans relancer le serveur.

use diesel::Connection;
use diesel::pg::PgConnection;
use diesel_migrations::MigrationHarness;

fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let with_dev_users = std::env::args().any(|arg| arg == "--dev-users");

    let db_url = std::env::var("DATABASE_URL")
        .map_err(|_| anyhow::anyhow!("DATABASE_URL doit être défini (voir .env.example)"))?;

    let mut conn = PgConnection::establish(&db_url)?;

    // Le seeder a besoin des tables : on s'assure que le schéma est à jour.
    conn.run_pending_migrations(app::db::MIGRATIONS)
        .map_err(|e| anyhow::anyhow!("échec des migrations : {e}"))?;

    let report = app::seed::seed_reference_data(&mut conn)?;
    println!(
        "Seed terminé : {} script(s), {} rôle(s) insérés ou mis à jour.",
        report.scripts, report.roles
    );

    if with_dev_users {
        let environment = std::env::var("ENVIRONMENT").unwrap_or_default();
        if environment.eq_ignore_ascii_case("production") {
            anyhow::bail!("--dev-users est refusé quand ENVIRONMENT=production");
        }
        let created = app::seed::seed_dev_users(&mut conn)?;
        println!(
            "Comptes de test : {created} créé(s). Pseudos « conteur » et « joueur1 » à « joueur15 », mot de passe « {} ».",
            app::seed::DEV_USERS_PASSWORD
        );
    }
    Ok(())
}
