-- Répartition des types de personnage selon le nombre de joueurs (scripts de base, hors Voyageurs).
-- Sert à proposer une composition par défaut au conteur ; une composition différente reste
-- possible (ex. le Baron ajoute des Étrangers).
CREATE TABLE IF NOT EXISTS composition_templates (
    player_count INT PRIMARY KEY CHECK (player_count > 0),
    townsfolk    INT NOT NULL CHECK (townsfolk >= 0),
    outsiders    INT NOT NULL CHECK (outsiders >= 0),
    minions      INT NOT NULL CHECK (minions >= 0),
    demons       INT NOT NULL CHECK (demons >= 0),
    CONSTRAINT composition_templates_total_check
        CHECK (townsfolk + outsiders + minions + demons = player_count)
);

INSERT INTO composition_templates (player_count, townsfolk, outsiders, minions, demons) VALUES
    (5,  3, 0, 1, 1),
    (6,  3, 1, 1, 1),
    (7,  5, 0, 1, 1),
    (8,  5, 1, 1, 1),
    (9,  5, 2, 1, 1),
    (10, 7, 0, 2, 1),
    (11, 7, 1, 2, 1),
    (12, 7, 2, 2, 1),
    (13, 9, 0, 3, 1),
    (14, 9, 1, 3, 1),
    (15, 9, 2, 3, 1)
ON CONFLICT (player_count) DO NOTHING;
