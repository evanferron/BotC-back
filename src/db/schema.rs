// @generated automatically by Diesel CLI.

pub mod sql_types {
    #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
    #[diesel(postgres_type(name = "action_kind"))]
    #[diesel(enum_type)]
    pub struct ActionKind;

    #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
    #[diesel(postgres_type(name = "action_status"))]
    #[diesel(enum_type)]
    pub struct ActionStatus;

    #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
    #[diesel(postgres_type(name = "alignment"))]
    #[diesel(enum_type)]
    pub struct Alignment;

    #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
    #[diesel(postgres_type(name = "character_type"))]
    #[diesel(enum_type)]
    pub struct CharacterType;

    #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
    #[diesel(postgres_type(name = "event_audience"))]
    #[diesel(enum_type)]
    pub struct EventAudience;

    #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
    #[diesel(postgres_type(name = "game_status"))]
    #[diesel(enum_type)]
    pub struct GameStatus;

    #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
    #[diesel(postgres_type(name = "message_kind"))]
    #[diesel(enum_type)]
    pub struct MessageKind;

    #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
    #[diesel(postgres_type(name = "nomination_status"))]
    #[diesel(enum_type)]
    pub struct NominationStatus;
}

diesel::table! {
    composition_templates (player_count) {
        player_count -> Int4,
        townsfolk -> Int4,
        outsiders -> Int4,
        minions -> Int4,
        demons -> Int4,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use super::sql_types::ActionStatus;

    day_actions (id) {
        id -> Uuid,
        game_id -> Uuid,
        round_number -> Int4,
        actor_id -> Uuid,
        #[max_length = 50]
        role_id -> Nullable<Varchar>,
        #[max_length = 50]
        action_type -> Varchar,
        status -> ActionStatus,
        target_id -> Nullable<Uuid>,
        storyteller_note -> Nullable<Text>,
        created_at -> Timestamptz,
        resolved_at -> Nullable<Timestamptz>,
    }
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
    game_cards (id) {
        id -> Uuid,
        game_id -> Uuid,
        #[max_length = 50]
        role_id -> Varchar,
        #[max_length = 50]
        shown_role_id -> Nullable<Varchar>,
        position -> Nullable<Int4>,
        picked_by -> Nullable<Uuid>,
        picked_at -> Nullable<Timestamptz>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use super::sql_types::EventAudience;

    game_events (id) {
        id -> Uuid,
        game_id -> Uuid,
        seq -> Int8,
        round_number -> Int4,
        #[max_length = 50]
        event_type -> Varchar,
        audience -> EventAudience,
        player_id -> Nullable<Uuid>,
        actor_user_id -> Nullable<Uuid>,
        payload -> Jsonb,
        is_undone -> Bool,
        created_at -> Timestamptz,
    }
}

diesel::table! {
    game_kicks (game_id, user_id) {
        game_id -> Uuid,
        user_id -> Uuid,
        kicked_at -> Timestamptz,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use super::sql_types::Alignment;

    game_players (id) {
        id -> Uuid,
        game_id -> Uuid,
        user_id -> Uuid,
        #[max_length = 50]
        role_id -> Nullable<Varchar>,
        #[max_length = 50]
        shown_role_id -> Nullable<Varchar>,
        current_alignment -> Nullable<Alignment>,
        is_alive -> Bool,
        has_ghost_vote -> Bool,
        seat_position -> Nullable<Int4>,
        pick_order -> Nullable<Int4>,
        joined_at -> Timestamptz,
        #[max_length = 50]
        registered_role_id -> Nullable<Varchar>,
        storyteller_note -> Nullable<Text>,
        left_at -> Nullable<Timestamptz>,
    }
}

diesel::table! {
    game_snapshots (id) {
        id -> Uuid,
        game_id -> Uuid,
        event_seq -> Int8,
        label -> Text,
        state -> Jsonb,
        is_undone -> Bool,
        created_at -> Timestamptz,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use super::sql_types::GameStatus;
    use super::sql_types::Alignment;

    games (id) {
        id -> Uuid,
        #[max_length = 10]
        room_code -> Varchar,
        storyteller_id -> Uuid,
        #[max_length = 50]
        script_id -> Varchar,
        status -> GameStatus,
        player_count -> Int4,
        current_round -> Int4,
        winner -> Nullable<Alignment>,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
        end_reason -> Nullable<Text>,
        paused_at -> Nullable<Timestamptz>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use super::sql_types::ActionKind;
    use super::sql_types::ActionStatus;

    night_actions (id) {
        id -> Uuid,
        game_id -> Uuid,
        round_number -> Int4,
        step_order -> Int4,
        #[max_length = 50]
        role_id -> Nullable<Varchar>,
        actor_id -> Nullable<Uuid>,
        #[max_length = 50]
        action_type -> Varchar,
        action_kind -> ActionKind,
        status -> ActionStatus,
        target_id -> Nullable<Uuid>,
        second_target_id -> Nullable<Uuid>,
        #[max_length = 50]
        target_role_id -> Nullable<Varchar>,
        storyteller_note -> Nullable<Text>,
        created_at -> Timestamptz,
        resolved_at -> Nullable<Timestamptz>,
        effects_applied -> Bool,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use super::sql_types::NominationStatus;

    nominations (id) {
        id -> Uuid,
        game_id -> Uuid,
        round_number -> Int4,
        nominee_id -> Uuid,
        nominator_id -> Nullable<Uuid>,
        status -> NominationStatus,
        yes_count -> Nullable<Int4>,
        executed -> Nullable<Bool>,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use super::sql_types::MessageKind;

    player_messages (id) {
        id -> Uuid,
        game_id -> Uuid,
        recipient_id -> Uuid,
        night_action_id -> Nullable<Uuid>,
        round_number -> Int4,
        kind -> MessageKind,
        content -> Nullable<Text>,
        payload -> Jsonb,
        created_at -> Timestamptz,
        read_at -> Nullable<Timestamptz>,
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
    use super::sql_types::ActionKind;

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
        first_night_order -> Nullable<Int4>,
        other_night_order -> Nullable<Int4>,
        first_night_action -> ActionKind,
        other_night_action -> ActionKind,
        day_action -> ActionKind,
        first_night_reminder -> Nullable<Text>,
        other_night_reminder -> Nullable<Text>,
        can_choose_self -> Bool,
    }
}

diesel::table! {
    scripts (id) {
        #[max_length = 50]
        id -> Varchar,
        #[max_length = 100]
        name -> Varchar,
        description -> Nullable<Text>,
        minion_info_order -> Int4,
        demon_info_order -> Int4,
    }
}

diesel::table! {
    users (id) {
        id -> Uuid,
        #[max_length = 50]
        pseudo -> Varchar,
        #[max_length = 255]
        password -> Varchar,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
    }
}

diesel::table! {
    votes (id) {
        id -> Uuid,
        nomination_id -> Uuid,
        voter_id -> Uuid,
        is_yes -> Bool,
        used_ghost_vote -> Bool,
        created_at -> Timestamptz,
    }
}

diesel::joinable!(day_actions -> games (game_id));
diesel::joinable!(day_actions -> roles (role_id));
diesel::joinable!(demon_bluffs -> games (game_id));
diesel::joinable!(demon_bluffs -> roles (role_id));
diesel::joinable!(game_cards -> game_players (picked_by));
diesel::joinable!(game_cards -> games (game_id));
diesel::joinable!(game_events -> game_players (player_id));
diesel::joinable!(game_events -> games (game_id));
diesel::joinable!(game_events -> users (actor_user_id));
diesel::joinable!(game_kicks -> games (game_id));
diesel::joinable!(game_kicks -> users (user_id));
diesel::joinable!(game_players -> games (game_id));
diesel::joinable!(game_players -> users (user_id));
diesel::joinable!(game_snapshots -> games (game_id));
diesel::joinable!(games -> scripts (script_id));
diesel::joinable!(games -> users (storyteller_id));
diesel::joinable!(night_actions -> games (game_id));
diesel::joinable!(nominations -> games (game_id));
diesel::joinable!(player_messages -> game_players (recipient_id));
diesel::joinable!(player_messages -> games (game_id));
diesel::joinable!(player_messages -> night_actions (night_action_id));
diesel::joinable!(player_tokens -> game_players (target_player_id));
diesel::joinable!(player_tokens -> games (game_id));
diesel::joinable!(roles -> scripts (script_id));
diesel::joinable!(votes -> game_players (voter_id));
diesel::joinable!(votes -> nominations (nomination_id));

diesel::allow_tables_to_appear_in_same_query!(
    composition_templates,
    day_actions,
    demon_bluffs,
    game_cards,
    game_events,
    game_kicks,
    game_players,
    game_snapshots,
    games,
    night_actions,
    nominations,
    player_messages,
    player_tokens,
    roles,
    scripts,
    users,
    votes,
);
