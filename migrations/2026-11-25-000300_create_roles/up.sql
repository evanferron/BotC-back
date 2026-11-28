-- Types de personnage (Voyageurs hors périmètre initial, cf. PRODUCT.md).
CREATE TYPE character_type AS ENUM ('TOWNSFOLK', 'OUTSIDER', 'MINION', 'DEMON');
-- Camp. Partagé avec games.winner et game_players.current_alignment.
CREATE TYPE alignment AS ENUM ('GOOD', 'EVIL');
-- Gabarit d'action d'un rôle (écran affiché au joueur). Partagé avec night_actions.
--   NONE               : le rôle n'agit pas à ce moment-là
--   CHOOSE_ONE_PLAYER  : le joueur choisit un joueur
--   CHOOSE_TWO_PLAYERS : le joueur choisit deux joueurs
--   CHOOSE_ROLE        : le joueur choisit un rôle
--   CONFIRM            : simple confirmation (le joueur reçoit une information du conteur)
CREATE TYPE action_kind AS ENUM ('NONE', 'CHOOSE_ONE_PLAYER', 'CHOOSE_TWO_PLAYERS', 'CHOOSE_ROLE', 'CONFIRM');

-- Rôles. L'id est un identifiant lisible (slug), ex. 'washerwoman'. Contenu chargé au démarrage
-- depuis data/scripts/ (seed).
CREATE TABLE roles (
    id                   VARCHAR(50)    PRIMARY KEY,
    script_id            VARCHAR(50)    REFERENCES scripts(id),
    name                 VARCHAR(50)    NOT NULL,
    character_type       character_type NOT NULL,
    default_alignment    alignment      NOT NULL,
    ability_description  TEXT,
    -- Ordre de réveil (NULL = ne se réveille pas cette nuit-là).
    first_night_order    INT,
    other_night_order    INT,
    -- Gabarit d'action pour la première nuit, les nuits suivantes et le jour (ex. Pourfendeur).
    first_night_action   action_kind    NOT NULL DEFAULT 'NONE',
    other_night_action   action_kind    NOT NULL DEFAULT 'NONE',
    day_action           action_kind    NOT NULL DEFAULT 'NONE',
    -- Consigne affichée au conteur sur l'écran « ordre de nuit ».
    first_night_reminder TEXT,
    other_night_reminder TEXT,
    -- Le rôle peut-il se désigner lui-même dans ses demandes de nuit ? (le Moine : non)
    can_choose_self      BOOLEAN        NOT NULL DEFAULT TRUE
);

CREATE INDEX idx_roles_script_id ON roles (script_id);
-- Deux rôles d'un même script ne partagent pas une place dans l'ordre de nuit.
CREATE UNIQUE INDEX idx_roles_first_night_order
    ON roles (script_id, first_night_order) WHERE first_night_order IS NOT NULL;
CREATE UNIQUE INDEX idx_roles_other_night_order
    ON roles (script_id, other_night_order) WHERE other_night_order IS NOT NULL;
