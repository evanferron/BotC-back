-- Statut d'une nomination :
--   NOMINATED : le conteur a enregistré la nomination
--   VOTING    : le vote est ouvert
--   CLOSED    : vote clos et décompté
--   CANCELLED : nomination annulée par le conteur
CREATE TYPE nomination_status AS ENUM ('NOMINATED', 'VOTING', 'CLOSED', 'CANCELLED');

-- Nominations du jour, saisies par le conteur pendant le conseil.
CREATE TABLE IF NOT EXISTS nominations (
    id           UUID              PRIMARY KEY DEFAULT uuid_generate_v4(),
    game_id      UUID              NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    round_number INT               NOT NULL,
    nominee_id   UUID              NOT NULL REFERENCES game_players(id) ON DELETE CASCADE,
    -- Joueur qui a nommé (facultatif).
    nominator_id UUID              REFERENCES game_players(id) ON DELETE SET NULL,
    status       nomination_status NOT NULL DEFAULT 'NOMINATED',
    -- Nombre de votes « pour », calculé à la clôture.
    yes_count    INT,
    -- Décision du conteur après le vote : NULL tant qu'il n'a pas tranché.
    executed     BOOLEAN,
    created_at   TIMESTAMP         NOT NULL DEFAULT NOW(),
    updated_at   TIMESTAMP         NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_nominations_game_round ON nominations(game_id, round_number);
CREATE INDEX IF NOT EXISTS idx_nominations_nominee_id ON nominations(nominee_id);
CREATE INDEX IF NOT EXISTS idx_nominations_nominator_id ON nominations(nominator_id);
-- Un seul vote ouvert à la fois par partie.
CREATE UNIQUE INDEX IF NOT EXISTS idx_nominations_one_open_vote
    ON nominations(game_id) WHERE status = 'VOTING';

CREATE TRIGGER set_updated_at BEFORE UPDATE ON nominations
    FOR EACH ROW EXECUTE FUNCTION trigger_set_updated_at();
