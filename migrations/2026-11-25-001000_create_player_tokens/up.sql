-- Statuts posés sur un joueur (empoisonné, ivre, protégé…). Un statut retiré est désactivé, pas
-- supprimé, pour l'historique : un joueur ne porte qu'une fois chaque statut actif.
CREATE TABLE player_tokens (
    id               UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    game_id          UUID        NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    target_player_id UUID        NOT NULL REFERENCES game_players(id) ON DELETE CASCADE,
    token_name       VARCHAR(50) NOT NULL,
    is_active        BOOLEAN     NOT NULL DEFAULT TRUE
);

CREATE INDEX idx_player_tokens_game_id ON player_tokens (game_id);
CREATE INDEX idx_player_tokens_target_player_id ON player_tokens (target_player_id);
CREATE UNIQUE INDEX idx_player_tokens_active_unique
    ON player_tokens (target_player_id, token_name) WHERE is_active;
