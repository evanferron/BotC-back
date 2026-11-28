-- Statut d'une action (de nuit ou de jour). Partagé avec day_actions.
--   PENDING        : étape prévue, pas encore déclenchée
--   WAITING_PLAYER : le joueur a reçu la demande, en attente de son choix
--   RECEIVED       : choix reçu, en attente de la décision du conteur
--   ACCEPTED       : le conteur a validé le choix
--   MODIFIED       : le conteur a corrigé le choix (les cibles contiennent la version finale ;
--                    le choix d'origine est conservé dans game_events)
--   IGNORED        : le conteur n'applique pas le choix
--   SKIPPED        : le conteur a passé l'étape
CREATE TYPE action_status AS ENUM (
    'PENDING', 'WAITING_PLAYER', 'RECEIVED', 'ACCEPTED', 'MODIFIED', 'IGNORED', 'SKIPPED'
);

-- Étapes de nuit : une ligne par réveil, générée à l'entrée de chaque nuit à partir de l'ordre
-- de nuit des rôles en jeu. Une étape contient la consigne, le choix du joueur et la décision du
-- conteur.
CREATE TABLE night_actions (
    id               UUID          PRIMARY KEY DEFAULT gen_random_uuid(),
    game_id          UUID          NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    round_number     INT           NOT NULL,
    -- Position de l'étape dans la nuit.
    step_order       INT           NOT NULL,
    -- Rôle réveillé ; NULL pour une étape sans rôle (ex. informations des Sbires et du Démon).
    role_id          VARCHAR(50)   REFERENCES roles(id),
    -- Joueur réveillé ; NULL pour une étape qui ne concerne pas un joueur unique.
    actor_id         UUID          REFERENCES game_players(id) ON DELETE CASCADE,
    -- Libellé technique de l'étape (ex. 'imp_kill', 'minion_info').
    action_type      VARCHAR(50)   NOT NULL,
    action_kind      action_kind   NOT NULL DEFAULT 'NONE',
    status           action_status NOT NULL DEFAULT 'PENDING',
    -- Choix : jusqu'à deux joueurs et un rôle, selon action_kind.
    target_id        UUID          REFERENCES game_players(id) ON DELETE SET NULL,
    second_target_id UUID          REFERENCES game_players(id) ON DELETE SET NULL,
    target_role_id   VARCHAR(50)   REFERENCES roles(id),
    storyteller_note TEXT,
    created_at       TIMESTAMPTZ   NOT NULL DEFAULT NOW(),
    resolved_at      TIMESTAMPTZ,
    -- Étape traitée par la nuit automatique (effets appliqués, information envoyée).
    effects_applied  BOOLEAN       NOT NULL DEFAULT FALSE,
    CONSTRAINT night_actions_game_round_step_unique UNIQUE (game_id, round_number, step_order)
);

CREATE INDEX idx_night_actions_actor_id ON night_actions (actor_id);
CREATE INDEX idx_night_actions_target_id ON night_actions (target_id);
CREATE INDEX idx_night_actions_second_target_id ON night_actions (second_target_id);
