-- Rôles « bluff » montrés au démon (rôles non distribués).
CREATE TABLE IF NOT EXISTS demon_bluffs (
    id      UUID        PRIMARY KEY DEFAULT uuid_generate_v4(),
    game_id UUID        NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    role_id VARCHAR(50) NOT NULL REFERENCES roles(id),
    CONSTRAINT demon_bluffs_game_role_unique UNIQUE (game_id, role_id)
);

CREATE INDEX IF NOT EXISTS idx_demon_bluffs_role_id ON demon_bluffs(role_id);
