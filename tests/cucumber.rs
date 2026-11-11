mod steps {
    pub mod auth_steps;
    pub mod game_steps;
    pub mod user_steps;
}
mod common;

use cucumber::World;
use steps::game_steps::GameWorld;
use steps::user_steps::UsersWorld;

use crate::{common::reset_db, steps::auth_steps::AuthWorld};

#[tokio::main]
async fn main() {
    // AUTH
    reset_db();
    AuthWorld::cucumber()
        .max_concurrent_scenarios(1)
        .run("tests/features/auth.feature")
        .await;

    // USERS
    reset_db();
    UsersWorld::cucumber()
        .max_concurrent_scenarios(1)
        .run("tests/features/user.feature")
        .await;

    // GAMES (parties et lobby)
    reset_db();
    GameWorld::cucumber()
        .max_concurrent_scenarios(1)
        .run("tests/features/game.feature")
        .await;

    // DISTRIBUTION (lancement et choix des cartes)
    GameWorld::cucumber()
        .max_concurrent_scenarios(1)
        .run("tests/features/distribution.feature")
        .await;

    // NUIT (moteur de nuit et messages du conteur)
    GameWorld::cucumber()
        .max_concurrent_scenarios(1)
        .run("tests/features/night.feature")
        .await;
}
