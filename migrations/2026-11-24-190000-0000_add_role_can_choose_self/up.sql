-- Un rôle peut-il se choisir lui-même dans ses demandes de nuit ? (le Moine : non)
ALTER TABLE roles ADD COLUMN can_choose_self BOOLEAN NOT NULL DEFAULT TRUE;
