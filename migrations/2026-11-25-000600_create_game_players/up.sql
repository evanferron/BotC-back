-- Joueurs d'une partie. Tout joueur a un compte (pseudo + mot de passe) : user_id est obligatoire.
-- Contient des informations secrètes (rôle, alignement) : ne jamais les exposer à un autre joueur.
CREATE TABLE game_players (
    id                 UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    game_id            UUID        NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    user_id            UUID        NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    -- Rôle réel, attribué lors de la distribution (NULL en LOBBY).
    role_id            VARCHAR(50) REFERENCES roles(id),
    -- Rôle affiché au joueur, s'il diffère du rôle réel (ex. l'Ivrogne). NULL = identique à role_id.
    shown_role_id      VARCHAR(50) REFERENCES roles(id),
    current_alignment  alignment,
    is_alive           BOOLEAN     NOT NULL DEFAULT TRUE,
    has_ghost_vote     BOOLEAN     NOT NULL DEFAULT TRUE,
    -- Place autour de la table.
    seat_position      INT,
    -- Ordre de passage pour choisir une carte, tiré au hasard au lancement.
    pick_order         INT,
    joined_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    -- Rôle sous lequel les capacités perçoivent le joueur (ex. l'Espion qui passe pour un Villageois,
    -- le Reclus qui passe pour un Sbire). NULL = son rôle réel. Fixé par le conteur.
    registered_role_id VARCHAR(50) REFERENCES roles(id),
    -- Note privée du conteur sur ce joueur.
    storyteller_note   TEXT,
    -- Joueur parti en cours de partie (exclu, parti, devenu conteur) : sa place et son rôle restent
    -- au grimoire, mais il n'a plus accès à la partie.
    left_at            TIMESTAMPTZ,
    -- Un compte ne rejoint qu'une fois une partie ; une place et un tour de pioche ne sont occupés
    -- que par un joueur.
    CONSTRAINT game_players_game_user_unique UNIQUE (game_id, user_id),
    CONSTRAINT game_players_game_seat_unique UNIQUE (game_id, seat_position),
    CONSTRAINT game_players_game_pick_order_unique UNIQUE (game_id, pick_order)
);

CREATE INDEX idx_game_players_user_id ON game_players (user_id);
CREATE INDEX idx_game_players_role_id ON game_players (role_id);
