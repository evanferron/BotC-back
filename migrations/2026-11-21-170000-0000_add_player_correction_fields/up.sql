-- Fiche de correction du conteur (Grimoire).
ALTER TABLE game_players
    -- Rôle sous lequel le joueur est perçu par les capacités (ex. l'Espion qui passe pour un Villageois,
    -- le Reclus qui passe pour un Sbire). NULL = son rôle réel. Fixé par le conteur.
    ADD COLUMN registered_role_id VARCHAR(50) REFERENCES roles(id),
    -- Note privée du conteur sur ce joueur.
    ADD COLUMN storyteller_note   TEXT;
