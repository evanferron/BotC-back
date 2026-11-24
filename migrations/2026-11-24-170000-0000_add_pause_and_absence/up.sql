-- Pause décidée par le conteur : la partie ne peut plus avancer tant qu'elle n'a pas repris.
ALTER TABLE games ADD COLUMN paused_at TIMESTAMPTZ;
-- Joueur parti en cours de partie (exclu, parti, devenu conteur) : sa place et son rôle restent au
-- grimoire, mais il n'a plus accès à la partie.
ALTER TABLE game_players ADD COLUMN left_at TIMESTAMPTZ;
