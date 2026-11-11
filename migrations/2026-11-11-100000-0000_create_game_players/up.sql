-- Joueurs d'une partie. Tout joueur a un compte (pseudo + mot de passe) : user_id est obligatoire.
-- Contient des informations secrètes (rôle, alignement) : ne jamais les exposer à un autre joueur.
CREATE TABLE IF NOT EXISTS game_players (
    id                UUID        PRIMARY KEY DEFAULT uuid_generate_v4(),
    game_id           UUID        NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    user_id           UUID        NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    -- Rôle réel, attribué lors de la distribution (NULL en LOBBY).
    role_id           VARCHAR(50) REFERENCES roles(id),
    -- Rôle affiché au joueur, s'il diffère du rôle réel (ex. l'Ivrogne). NULL = identique à role_id.
    shown_role_id     VARCHAR(50) REFERENCES roles(id),
    current_alignment alignment,
    is_alive          BOOLEAN     NOT NULL DEFAULT TRUE,
    has_ghost_vote    BOOLEAN     NOT NULL DEFAULT TRUE,
    -- Place autour de la table.
    seat_position     INT,
    -- Ordre de passage pour choisir une carte, tiré au hasard au lancement.
    pick_order        INT,
    joined_at         TIMESTAMP   NOT NULL DEFAULT NOW(),
    -- Un compte ne rejoint qu'une fois une partie ; une place et un tour de pioche ne sont occupés que par un joueur.
    CONSTRAINT game_players_game_user_unique UNIQUE (game_id, user_id),
    CONSTRAINT game_players_game_seat_unique UNIQUE (game_id, seat_position),
    CONSTRAINT game_players_game_pick_order_unique UNIQUE (game_id, pick_order)
);

CREATE INDEX IF NOT EXISTS idx_game_players_user_id ON game_players(user_id);
CREATE INDEX IF NOT EXISTS idx_game_players_role_id ON game_players(role_id);
