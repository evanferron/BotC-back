-- Actions de nuit effectuées par un joueur (acteur) sur une éventuelle cible.
CREATE TABLE IF NOT EXISTS night_actions (
    id           UUID        PRIMARY KEY DEFAULT uuid_generate_v4(),
    game_id      UUID        NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    actor_id     UUID        NOT NULL REFERENCES game_players(id) ON DELETE CASCADE,
    target_id    UUID        REFERENCES game_players(id) ON DELETE SET NULL,
    round_number INT         NOT NULL,
    action_type  VARCHAR(50) NOT NULL,
    created_at   TIMESTAMP   NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_night_actions_game_round ON night_actions(game_id, round_number);
CREATE INDEX IF NOT EXISTS idx_night_actions_actor_id ON night_actions(actor_id);
CREATE INDEX IF NOT EXISTS idx_night_actions_target_id ON night_actions(target_id);
