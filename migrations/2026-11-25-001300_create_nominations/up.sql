-- Statut d'une nomination :
--   NOMINATED : le conteur a enregistré la nomination
--   VOTING    : le vote est ouvert
--   CLOSED    : vote clos et décompté
--   CANCELLED : nomination annulée par le conteur
CREATE TYPE nomination_status AS ENUM ('NOMINATED', 'VOTING', 'CLOSED', 'CANCELLED');

-- Nominations du jour, saisies par le conteur pendant le conseil.
CREATE TABLE nominations (
    id           UUID              PRIMARY KEY DEFAULT gen_random_uuid(),
    game_id      UUID              NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    round_number INT               NOT NULL,
    nominee_id   UUID              NOT NULL REFERENCES game_players(id) ON DELETE CASCADE,
    -- Joueur qui a nommé (facultatif).
    nominator_id UUID              REFERENCES game_players(id) ON DELETE SET NULL,
    status       nomination_status NOT NULL DEFAULT 'NOMINATED',
    -- Nombre de votes « pour », calculé à la clôture.
    yes_count    INT,
    -- Exécution décidée à la fin du jour : NULL tant que le jour n'est pas fini.
    executed     BOOLEAN,
    created_at   TIMESTAMPTZ       NOT NULL DEFAULT NOW(),
    updated_at   TIMESTAMPTZ       NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_nominations_game_round ON nominations (game_id, round_number);
CREATE INDEX idx_nominations_nominee_id ON nominations (nominee_id);
CREATE INDEX idx_nominations_nominator_id ON nominations (nominator_id);
-- Un seul vote ouvert à la fois par partie.
CREATE UNIQUE INDEX idx_nominations_one_open_vote
    ON nominations (game_id) WHERE status = 'VOTING';

SELECT diesel_manage_updated_at('nominations');
