// @generated automatically by Diesel CLI.

pub mod sql_types {
    #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
    #[diesel(postgres_type(name = "game_status"))]
    pub struct GameStatus;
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
    users (id) {
        id -> Uuid,
        #[max_length = 255]
        email -> Varchar,
        #[max_length = 255]
        password -> Varchar,
        #[max_length = 100]
        first_name -> Varchar,
        #[max_length = 100]
        last_name -> Varchar,
        created_at -> Timestamp,
        updated_at -> Timestamp,
    }
}

diesel::joinable!(games -> users (storyteller_id));

diesel::allow_tables_to_appear_in_same_query!(games, users,);
