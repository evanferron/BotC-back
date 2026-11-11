-- Joueurs d'une partie. user_id est nullable pour les joueurs invités (sans compte).
CREATE TABLE IF NOT EXISTS game_players (
    id                UUID      PRIMARY KEY DEFAULT uuid_generate_v4(),
    game_id           UUID      NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    user_id           UUID      REFERENCES users(id) ON DELETE SET NULL,
    -- Rôle et alignement attribués lors de la distribution (NULL en LOBBY).
    role_id           VARCHAR(50) REFERENCES roles(id),
    current_alignment alignment,
    is_alive          BOOLEAN   NOT NULL DEFAULT TRUE,
    has_ghost_vote    BOOLEAN   NOT NULL DEFAULT TRUE,
    seat_position     INT,
    joined_at         TIMESTAMP NOT NULL DEFAULT NOW(),
    -- Un compte ne rejoint qu'une fois une partie ; une place n'est occupée que par un joueur.
    CONSTRAINT game_players_game_user_unique UNIQUE (game_id, user_id),
    CONSTRAINT game_players_game_seat_unique UNIQUE (game_id, seat_position)
);

CREATE INDEX IF NOT EXISTS idx_game_players_user_id ON game_players(user_id);
CREATE INDEX IF NOT EXISTS idx_game_players_role_id ON game_players(role_id);
