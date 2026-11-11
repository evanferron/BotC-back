-- Types de personnage et alignements (Voyageurs hors périmètre initial, cf. PRODUCT.md).
CREATE TYPE character_type AS ENUM ('TOWNSFOLK', 'OUTSIDER', 'MINION', 'DEMON');
-- Partagé avec game_players.current_alignment.
CREATE TYPE alignment AS ENUM ('GOOD', 'EVIL');

-- Rôles. L'id est un identifiant lisible (slug), ex. 'washerwoman'.
CREATE TABLE IF NOT EXISTS roles (
    id                  VARCHAR(50)    PRIMARY KEY,
    script_id           VARCHAR(50)    REFERENCES scripts(id),
    name                VARCHAR(50)    NOT NULL,
    character_type      character_type NOT NULL,
    default_alignment   alignment      NOT NULL,
    ability_description TEXT
);

CREATE INDEX IF NOT EXISTS idx_roles_script_id ON roles(script_id);
