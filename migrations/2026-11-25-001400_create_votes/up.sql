-- Votes des joueurs sur une nomination. Un vote est définitif : il n'est jamais modifié.
CREATE TABLE votes (
    id              UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    nomination_id   UUID        NOT NULL REFERENCES nominations(id) ON DELETE CASCADE,
    voter_id        UUID        NOT NULL REFERENCES game_players(id) ON DELETE CASCADE,
    -- TRUE = pour, FALSE = contre.
    is_yes          BOOLEAN     NOT NULL,
    -- Vote « pour » d'un joueur mort, qui consomme son vote fantôme.
    used_ghost_vote BOOLEAN     NOT NULL DEFAULT FALSE,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT votes_nomination_voter_unique UNIQUE (nomination_id, voter_id)
);

CREATE INDEX idx_votes_voter_id ON votes (voter_id);
