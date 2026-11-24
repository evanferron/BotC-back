//! Tests e2e Cucumber : `tests/features/*.feature`, exécutés sur le router complet.
//!
//! La base de test est recréée une fois au lancement (migrations + données de référence), puis
//! chaque scénario commence par « la base de données est réinitialisée » (Background), qui vide
//! comptes et parties : d'où l'exécution séquentielle.

mod common;

mod steps {
    pub mod auth_steps;
    pub mod autopilot_steps;
    pub mod common_steps;
    pub mod composition_steps;
    pub mod day_steps;
    pub mod end_steps;
    pub mod game_steps;
    pub mod grimoire_steps;
    pub mod journal_steps;
    pub mod script_steps;
    pub mod table_steps;
    pub mod user_steps;
    pub mod world;
}

use cucumber::World;
use steps::world::ApiWorld;

#[tokio::main]
async fn main() {
    common::reset_db().await;
    ApiWorld::cucumber()
        .max_concurrent_scenarios(1)
        .fail_on_skipped()
        .run_and_exit("tests/features")
        .await;
}
