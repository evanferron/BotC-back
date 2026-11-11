-- Cartes de la partie : la composition choisie par le conteur, une ligne par rôle en jeu.
-- Le nombre de cartes doit être égal à games.player_count (vérifié par le service).
-- Une carte par ligne rend le choix atomique : UPDATE ... WHERE picked_by IS NULL.
CREATE TABLE IF NOT EXISTS game_cards (
    id            UUID        PRIMARY KEY DEFAULT uuid_generate_v4(),
    game_id       UUID        NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    -- Rôle réel de la carte.
    role_id       VARCHAR(50) NOT NULL REFERENCES roles(id),
    -- Rôle vu par le joueur qui la prend (ex. l'Ivrogne). NULL = identique à role_id.
    shown_role_id VARCHAR(50) REFERENCES roles(id),
    -- Position face cachée, attribuée au lancement après mélange (NULL en LOBBY).
    position      INT,
    -- Joueur qui a choisi la carte (NULL tant qu'elle est disponible).
    picked_by     UUID        REFERENCES game_players(id) ON DELETE SET NULL,
    picked_at     TIMESTAMP,
    CONSTRAINT game_cards_game_position_unique UNIQUE (game_id, position),
    CONSTRAINT game_cards_game_picked_by_unique UNIQUE (game_id, picked_by)
);

CREATE INDEX IF NOT EXISTS idx_game_cards_role_id ON game_cards(role_id);
CREATE INDEX IF NOT EXISTS idx_game_cards_picked_by ON game_cards(picked_by);
