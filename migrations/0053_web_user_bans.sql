CREATE TABLE IF NOT EXISTS user_web_bans (
    user_id BIGINT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    reason TEXT NOT NULL DEFAULT '',
    banned_by BIGINT REFERENCES users(id) ON DELETE SET NULL,
    banned_by_name TEXT NOT NULL DEFAULT '',
    banned_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_user_web_bans_expires ON user_web_bans (expires_at);
