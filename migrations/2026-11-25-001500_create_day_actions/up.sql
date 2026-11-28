-- Capacités utilisées de jour (ex. le Pourfendeur), saisies par le conteur.
CREATE TABLE day_actions (
    id               UUID          PRIMARY KEY DEFAULT gen_random_uuid(),
    game_id          UUID          NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    round_number     INT           NOT NULL,
    actor_id         UUID          NOT NULL REFERENCES game_players(id) ON DELETE CASCADE,
    -- Rôle au titre duquel le joueur agit (le rôle affiché, que le joueur croit avoir).
    role_id          VARCHAR(50)   REFERENCES roles(id),
    action_type      VARCHAR(50)   NOT NULL,
    status           action_status NOT NULL DEFAULT 'RECEIVED',
    target_id        UUID          REFERENCES game_players(id) ON DELETE SET NULL,
    storyteller_note TEXT,
    created_at       TIMESTAMPTZ   NOT NULL DEFAULT NOW(),
    resolved_at      TIMESTAMPTZ
);

CREATE INDEX idx_day_actions_game_round ON day_actions (game_id, round_number);
CREATE INDEX idx_day_actions_actor_id ON day_actions (actor_id);
CREATE INDEX idx_day_actions_target_id ON day_actions (target_id);
