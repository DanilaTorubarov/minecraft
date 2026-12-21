CREATE TABLE discord_bot_kv (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE discord_dm_sent (
    dedupe_key TEXT PRIMARY KEY,
    sent_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX discord_dm_sent_sent_at ON discord_dm_sent(sent_at);
