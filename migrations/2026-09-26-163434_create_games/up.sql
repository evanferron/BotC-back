-- migrations/TIMESTAMP_create_games/up.sql

-- On crée les ENUMs spécifiques à la table games
CREATE TYPE game_status AS ENUM ('LOBBY', 'FIRST_NIGHT', 'DAY', 'NIGHT', 'ENDED');

CREATE TABLE IF NOT EXISTS games (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    room_code VARCHAR(10) UNIQUE NOT NULL,
    storyteller_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    script_id VARCHAR(50), -- On le laisse en VARCHAR pour l'instant, on pourra l'améliorer plus tard
    status game_status NOT NULL DEFAULT 'LOBBY',
    current_round INT NOT NULL DEFAULT 0,
    created_at TIMESTAMP NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMP NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_games_storyteller_id ON games(storyteller_id);
CREATE INDEX IF NOT EXISTS idx_games_room_code ON games(room_code);

CREATE TRIGGER set_updated_at BEFORE UPDATE ON games
    FOR EACH ROW EXECUTE FUNCTION trigger_set_updated_at();
