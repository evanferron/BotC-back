-- Scripts de jeu (ex. Trouble Brewing). L'id est un identifiant lisible (slug), ex. 'trouble_brewing'.
CREATE TABLE IF NOT EXISTS scripts (
    id          VARCHAR(50)  PRIMARY KEY,
    name        VARCHAR(100) NOT NULL,
    description TEXT
);
