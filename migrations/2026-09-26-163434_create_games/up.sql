-- Phases d'une partie, dans l'ordre du déroulé :
--   LOBBY        : les joueurs rejoignent avec le code de partie
--   DISTRIBUTION : chaque joueur choisit une carte face cachée, à tour de rôle
--   FIRST_NIGHT  : première nuit
--   DAY          : jour, discussion libre
--   COUNCIL      : le conteur a convoqué le conseil (nominations)
--   VOTING       : un vote est ouvert sur une nomination
--   NIGHT        : nuits suivantes
--   ENDED        : partie terminée
CREATE TYPE game_status AS ENUM (
    'LOBBY', 'DISTRIBUTION', 'FIRST_NIGHT', 'DAY', 'COUNCIL', 'VOTING', 'NIGHT', 'ENDED'
);

CREATE TABLE IF NOT EXISTS games (
    id             UUID         PRIMARY KEY DEFAULT uuid_generate_v4(),
    room_code      VARCHAR(10)  UNIQUE NOT NULL,
    storyteller_id UUID         NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    script_id      VARCHAR(50)  NOT NULL REFERENCES scripts(id),
    status         game_status  NOT NULL DEFAULT 'LOBBY',
    -- Nombre de joueurs prévu par la composition : le lancement n'est possible qu'une fois atteint.
    player_count   INT          NOT NULL CHECK (player_count > 0),
    current_round  INT          NOT NULL DEFAULT 0,
    -- Camp vainqueur, renseigné par le conteur à la fin de la partie.
    winner         alignment,
    created_at     TIMESTAMP    NOT NULL DEFAULT NOW(),
    updated_at     TIMESTAMP    NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_games_storyteller_id ON games(storyteller_id);

CREATE TRIGGER set_updated_at BEFORE UPDATE ON games
    FOR EACH ROW EXECUTE FUNCTION trigger_set_updated_at();
