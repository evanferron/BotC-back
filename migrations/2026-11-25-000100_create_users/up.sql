-- Comptes. Le pseudo est unique sans tenir compte de la casse : « Evan » et « evan » sont le même
-- compte (index sur lower(pseudo), utilisé aussi par la connexion).
CREATE TABLE users (
    id         UUID         PRIMARY KEY DEFAULT gen_random_uuid(),
    pseudo     VARCHAR(50)  NOT NULL,
    password   VARCHAR(255) NOT NULL,
    created_at TIMESTAMPTZ  NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ  NOT NULL DEFAULT NOW()
);

CREATE UNIQUE INDEX idx_users_pseudo_lower ON users (lower(pseudo));

SELECT diesel_manage_updated_at('users');
