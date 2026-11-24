-- Un événement adressé à un joueur garde son public (PLAYER) même si le joueur disparaît (compte
-- supprimé : `player_id` passe à NULL par la clé étrangère). L'ancienne contrainte exigeait un
-- joueur pour tout événement PLAYER : supprimer un compte qui avait joué échouait (erreur 500).
-- Seule règle conservée : un événement qui n'est pas adressé à un joueur n'en désigne aucun.
ALTER TABLE game_events DROP CONSTRAINT game_events_player_audience_check;
ALTER TABLE game_events ADD CONSTRAINT game_events_player_audience_check
    CHECK (audience = 'PLAYER' OR player_id IS NULL);
