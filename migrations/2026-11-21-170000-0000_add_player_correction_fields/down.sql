ALTER TABLE game_players
    DROP COLUMN IF EXISTS storyteller_note,
    DROP COLUMN IF EXISTS registered_role_id;
