-- Les événements de joueurs supprimés ne respectent pas l'ancienne contrainte : ils sont retirés.
DELETE FROM game_events WHERE audience = 'PLAYER' AND player_id IS NULL;
ALTER TABLE game_events DROP CONSTRAINT game_events_player_audience_check;
ALTER TABLE game_events ADD CONSTRAINT game_events_player_audience_check
    CHECK ((audience = 'PLAYER') = (player_id IS NOT NULL));
