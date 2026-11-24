-- Étape traitée par la nuit automatique (effets appliqués, information envoyée).
ALTER TABLE night_actions ADD COLUMN IF NOT EXISTS effects_applied BOOLEAN NOT NULL DEFAULT FALSE;
