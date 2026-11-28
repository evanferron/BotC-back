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

CREATE TABLE games (
    id             UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    -- Code à 6 caractères donné aux joueurs, unique pour toujours (parties terminées comprises).
    room_code      VARCHAR(10) NOT NULL UNIQUE,
    storyteller_id UUID        NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    script_id      VARCHAR(50) NOT NULL REFERENCES scripts(id),
    status         game_status NOT NULL DEFAULT 'LOBBY',
    -- Nombre de joueurs prévu par la composition : le lancement n'est possible qu'une fois atteint.
    player_count   INT         NOT NULL CHECK (player_count > 0),
    current_round  INT         NOT NULL DEFAULT 0,
    -- Camp vainqueur, renseigné à la fin de la partie.
    winner         alignment,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    -- Raison de la fin, annoncée avec le camp vainqueur (ex. « Le Démon a été exécuté »).
    end_reason     TEXT,
    -- Pause décidée par le conteur : la partie n'avance plus tant qu'elle n'a pas repris.
    paused_at      TIMESTAMPTZ
);

CREATE INDEX idx_games_storyteller_id ON games (storyteller_id);
CREATE INDEX idx_games_script_id ON games (script_id);

SELECT diesel_manage_updated_at('games');
