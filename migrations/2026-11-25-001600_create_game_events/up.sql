-- Destinataires d'un événement :
--   PUBLIC      : tous les membres de la partie
--   STORYTELLER : le conteur uniquement
--   PLAYER      : un seul joueur (player_id)
CREATE TYPE event_audience AS ENUM ('PUBLIC', 'STORYTELLER', 'PLAYER');

-- Journal de la partie : une ligne par action. Sert à l'historique du conteur, à l'annulation,
-- à ordonner les événements temps réel (seq) et au débogage.
-- seq est interne : ne jamais l'envoyer à un joueur (ses sauts révéleraient une activité de nuit).
CREATE TABLE game_events (
    id            UUID           PRIMARY KEY DEFAULT gen_random_uuid(),
    game_id       UUID           NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    -- Numéro d'ordre croissant au sein de la partie.
    seq           BIGINT         NOT NULL,
    round_number  INT            NOT NULL,
    -- Type d'événement (ex. 'player_joined', 'card_picked', 'correction').
    event_type    VARCHAR(50)    NOT NULL,
    audience      event_audience NOT NULL,
    -- Destinataire si audience = PLAYER. Passe à NULL si le joueur disparaît (compte supprimé) :
    -- l'événement reste adressé à un joueur, sans qu'on sache lequel.
    player_id     UUID           REFERENCES game_players(id) ON DELETE SET NULL,
    -- Compte à l'origine de l'action (conteur ou joueur), NULL pour une action du système.
    actor_user_id UUID           REFERENCES users(id) ON DELETE SET NULL,
    payload       JSONB          NOT NULL DEFAULT '{}',
    -- Action annulée par le conteur.
    is_undone     BOOLEAN        NOT NULL DEFAULT FALSE,
    created_at    TIMESTAMPTZ    NOT NULL DEFAULT NOW(),
    CONSTRAINT game_events_game_seq_unique UNIQUE (game_id, seq),
    -- Un événement qui n'est pas adressé à un joueur n'en désigne aucun.
    CONSTRAINT game_events_player_audience_check
        CHECK (audience = 'PLAYER' OR player_id IS NULL)
);

CREATE INDEX idx_game_events_game_audience_player ON game_events (game_id, audience, player_id);
CREATE INDEX idx_game_events_player_id ON game_events (player_id);
CREATE INDEX idx_game_events_actor_user_id ON game_events (actor_user_id);
