// @generated automatically by Diesel CLI.

pub mod sql_types {
    #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
    #[diesel(postgres_type(name = "alignment"))]
    pub struct Alignment;

    #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
    #[diesel(postgres_type(name = "character_type"))]
    pub struct CharacterType;

    #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
    #[diesel(postgres_type(name = "game_status"))]
    pub struct GameStatus;
}

diesel::table! {
    demon_bluffs (id) {
        id -> Uuid,
        game_id -> Uuid,
        #[max_length = 50]
        role_id -> Varchar,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use super::sql_types::Alignment;

    game_players (id) {
        id -> Uuid,
        game_id -> Uuid,
        user_id -> Nullable<Uuid>,
        #[max_length = 50]
        role_id -> Nullable<Varchar>,
        current_alignment -> Nullable<Alignment>,
        is_alive -> Bool,
        has_ghost_vote -> Bool,
        seat_position -> Nullable<Int4>,
        joined_at -> Timestamp,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use super::sql_types::GameStatus;

    games (id) {
        id -> Uuid,
        #[max_length = 10]
        room_code -> Varchar,
        storyteller_id -> Uuid,
        #[max_length = 50]
        script_id -> Nullable<Varchar>,
        status -> GameStatus,
        current_round -> Int4,
        created_at -> Timestamp,
        updated_at -> Timestamp,
    }
}

diesel::table! {
    night_actions (id) {
        id -> Uuid,
        game_id -> Uuid,
        actor_id -> Uuid,
        target_id -> Nullable<Uuid>,
        round_number -> Int4,
        #[max_length = 50]
        action_type -> Varchar,
        created_at -> Timestamp,
    }
}

diesel::table! {
    player_tokens (id) {
        id -> Uuid,
        game_id -> Uuid,
        target_player_id -> Uuid,
        #[max_length = 50]
        token_name -> Varchar,
        is_active -> Bool,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use super::sql_types::CharacterType;
    use super::sql_types::Alignment;

    roles (id) {
        #[max_length = 50]
        id -> Varchar,
        #[max_length = 50]
        script_id -> Nullable<Varchar>,
        #[max_length = 50]
        name -> Varchar,
        character_type -> CharacterType,
        default_alignment -> Alignment,
        ability_description -> Nullable<Text>,
    }
}

diesel::table! {
    scripts (id) {
        #[max_length = 50]
        id -> Varchar,
        #[max_length = 100]
        name -> Varchar,
        description -> Nullable<Text>,
    }
}

diesel::table! {
    users (id) {
        id -> Uuid,
        #[max_length = 50]
        pseudo -> Varchar,
        #[max_length = 255]
        password -> Varchar,
        created_at -> Timestamp,
        updated_at -> Timestamp,
    }
}

diesel::joinable!(demon_bluffs -> games (game_id));
diesel::joinable!(demon_bluffs -> roles (role_id));
diesel::joinable!(game_players -> games (game_id));
diesel::joinable!(game_players -> roles (role_id));
diesel::joinable!(game_players -> users (user_id));
diesel::joinable!(games -> scripts (script_id));
diesel::joinable!(games -> users (storyteller_id));
diesel::joinable!(night_actions -> games (game_id));
diesel::joinable!(player_tokens -> game_players (target_player_id));
diesel::joinable!(player_tokens -> games (game_id));
diesel::joinable!(roles -> scripts (script_id));

diesel::allow_tables_to_appear_in_same_query!(
    demon_bluffs,
    game_players,
    games,
    night_actions,
    player_tokens,
    roles,
    scripts,
    users,
);
