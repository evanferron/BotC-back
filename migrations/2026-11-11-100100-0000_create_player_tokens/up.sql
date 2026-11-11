-- Marqueurs (rappels) posés par le conteur sur un joueur (ex. empoisonné, protégé).
CREATE TABLE IF NOT EXISTS player_tokens (
    id               UUID        PRIMARY KEY DEFAULT uuid_generate_v4(),
    game_id          UUID        NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    target_player_id UUID        NOT NULL REFERENCES game_players(id) ON DELETE CASCADE,
    token_name       VARCHAR(50) NOT NULL,
    is_active        BOOLEAN     NOT NULL DEFAULT TRUE
);

CREATE INDEX IF NOT EXISTS idx_player_tokens_game_id ON player_tokens(game_id);
CREATE INDEX IF NOT EXISTS idx_player_tokens_target_player_id ON player_tokens(target_player_id);
