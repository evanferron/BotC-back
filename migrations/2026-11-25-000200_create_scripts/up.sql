-- Scripts de jeu (ex. Trouble Brewing). L'id est un identifiant lisible (slug), ex. 'trouble_brewing'.
-- Contenu chargé au démarrage depuis data/scripts/ (seed).
CREATE TABLE scripts (
    id          VARCHAR(50)  PRIMARY KEY,
    name        VARCHAR(100) NOT NULL,
    description TEXT,
    -- Place des informations d'équipe dans la première nuit (Sbires, puis Démon), dans la même
    -- échelle que roles.first_night_order. Données à partir de 7 joueurs.
    minion_info_order INT NOT NULL,
    demon_info_order  INT NOT NULL
);
