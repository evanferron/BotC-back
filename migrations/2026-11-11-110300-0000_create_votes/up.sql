-- Votes des joueurs sur une nomination. Modifiable tant que le vote est ouvert.
CREATE TABLE IF NOT EXISTS votes (
    id              UUID      PRIMARY KEY DEFAULT uuid_generate_v4(),
    nomination_id   UUID      NOT NULL REFERENCES nominations(id) ON DELETE CASCADE,
    voter_id        UUID      NOT NULL REFERENCES game_players(id) ON DELETE CASCADE,
    -- TRUE = pour, FALSE = contre.
    is_yes          BOOLEAN   NOT NULL,
    -- Vote d'un joueur mort qui consomme son vote fantôme.
    used_ghost_vote BOOLEAN   NOT NULL DEFAULT FALSE,
    created_at      TIMESTAMP NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMP NOT NULL DEFAULT NOW(),
    CONSTRAINT votes_nomination_voter_unique UNIQUE (nomination_id, voter_id)
);

CREATE INDEX IF NOT EXISTS idx_votes_voter_id ON votes(voter_id);

CREATE TRIGGER set_updated_at BEFORE UPDATE ON votes
    FOR EACH ROW EXECUTE FUNCTION trigger_set_updated_at();
