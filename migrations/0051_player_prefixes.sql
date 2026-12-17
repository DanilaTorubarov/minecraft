-- Custom visual roles & in-game prefixes assigned from the Admin Panel

CREATE TABLE IF NOT EXISTS custom_roles (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    slug TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    prefix TEXT NOT NULL,
    color TEXT NOT NULL DEFAULT '#38bdf8',
    priority INTEGER NOT NULL DEFAULT 100,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS player_custom_roles (
    username_lower TEXT PRIMARY KEY,
    username TEXT NOT NULL,
    role_id BIGINT NOT NULL REFERENCES custom_roles(id) ON DELETE CASCADE,
    assigned_by TEXT NOT NULL DEFAULT '',
    assigned_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_player_custom_roles_role_id
    ON player_custom_roles (role_id);
