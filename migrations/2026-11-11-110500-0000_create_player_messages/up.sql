-- Forme d'un message du conteur, qui détermine l'écran affiché au joueur :
--   TEXT      : texte libre
--   PLAYERS   : un ou plusieurs joueurs montrés
--   ROLES     : un ou plusieurs rôles montrés
--   NUMBER    : un nombre
--   YES_NO    : oui ou non
--   TEAM_INFO : informations de départ des Sbires et du Démon (alliés, rôles bluff)
CREATE TYPE message_kind AS ENUM ('TEXT', 'PLAYERS', 'ROLES', 'NUMBER', 'YES_NO', 'TEAM_INFO');

-- Messages privés du conteur vers un joueur. Restitués au joueur à la reconnexion.
CREATE TABLE IF NOT EXISTS player_messages (
    id              UUID         PRIMARY KEY DEFAULT uuid_generate_v4(),
    game_id         UUID         NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    recipient_id    UUID         NOT NULL REFERENCES game_players(id) ON DELETE CASCADE,
    -- Étape de nuit à laquelle le message répond (facultatif).
    night_action_id UUID         REFERENCES night_actions(id) ON DELETE SET NULL,
    round_number    INT          NOT NULL,
    kind            message_kind NOT NULL,
    -- Texte facultatif accompagnant le message.
    content         TEXT,
    -- Données structurées selon kind : { "player_ids": [...] }, { "role_ids": [...] },
    -- { "number": 2 }, { "answer": true }...
    payload         JSONB        NOT NULL DEFAULT '{}',
    created_at      TIMESTAMP    NOT NULL DEFAULT NOW(),
    read_at         TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_player_messages_game_recipient ON player_messages(game_id, recipient_id);
CREATE INDEX IF NOT EXISTS idx_player_messages_recipient_id ON player_messages(recipient_id);
CREATE INDEX IF NOT EXISTS idx_player_messages_night_action_id ON player_messages(night_action_id);
