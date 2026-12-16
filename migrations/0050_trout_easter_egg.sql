CREATE TABLE IF NOT EXISTS user_trout_progress (
    user_id BIGINT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    clicks BIGINT NOT NULL DEFAULT 0 CHECK (clicks >= 0),
    golden_hits INTEGER NOT NULL DEFAULT 0 CHECK (golden_hits >= 0),
    achievements TEXT[] NOT NULL DEFAULT '{}',
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
