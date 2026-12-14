-- Single-row persistent server maintenance banner & whitelist mode state
CREATE TABLE IF NOT EXISTS server_maintenance (
    id SMALLINT PRIMARY KEY CHECK (id = 1),
    enabled BOOLEAN NOT NULL DEFAULT FALSE,
    message TEXT NOT NULL DEFAULT '',
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_by BIGINT REFERENCES users(id) ON DELETE SET NULL
);

INSERT INTO server_maintenance (id, enabled, message)
VALUES (1, FALSE, '')
ON CONFLICT (id) DO NOTHING;
