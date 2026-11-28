-- Rôles « bluff » montrés au Démon (rôles non distribués).
CREATE TABLE demon_bluffs (
    id      UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    game_id UUID        NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    role_id VARCHAR(50) NOT NULL REFERENCES roles(id),
    CONSTRAINT demon_bluffs_game_role_unique UNIQUE (game_id, role_id)
);

CREATE INDEX idx_demon_bluffs_role_id ON demon_bluffs (role_id);
