pub mod schema;

use diesel_migrations::{EmbeddedMigrations, embed_migrations};

/// Migrations du schéma, embarquées dans le binaire (serveur, seeder, tests).
pub const MIGRATIONS: EmbeddedMigrations = embed_migrations!("./migrations");

pub mod composition_template;
pub mod day_action;
pub mod demon_bluff;
pub mod game;
pub mod game_card;
pub mod game_event;
pub mod game_player;
pub mod night_action;
pub mod nomination;
pub mod player_message;
pub mod player_token;
pub mod role;
pub mod script;
pub mod user;
pub mod vote;
