-- État complet d'une partie juste avant une action du conteur : permet de l'annuler.
CREATE TABLE IF NOT EXISTS game_snapshots (
    id          UUID        PRIMARY KEY DEFAULT uuid_generate_v4(),
    game_id     UUID        NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    -- Premier événement du journal produit par l'action (annulé avec elle)
    event_seq   BIGINT      NOT NULL,
    -- Action, en clair (« Fin du jour »)
    label       TEXT        NOT NULL,
    state       JSONB       NOT NULL,
    is_undone   BOOLEAN     NOT NULL DEFAULT FALSE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_game_snapshots_game_id ON game_snapshots(game_id, created_at);
