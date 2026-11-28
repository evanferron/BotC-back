-- Comptes exclus par le conteur pendant le lobby. Exclure supprime le joueur de la table ; sans
-- cette trace, il pourrait la rejoindre aussitôt avec le code. En cours de partie, l'exclusion
-- garde la place (game_players.left_at) et la partie lancée refuse déjà tout nouveau joueur.
CREATE TABLE game_kicks (
    game_id   UUID        NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    user_id   UUID        NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kicked_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (game_id, user_id)
);

CREATE INDEX idx_game_kicks_user_id ON game_kicks (user_id);
