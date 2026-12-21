CREATE TABLE telegram_accounts (
    user_id BIGINT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    telegram_id BIGINT NOT NULL UNIQUE,
    telegram_username TEXT NOT NULL,
    linked_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE telegram_link_codes (
    code_hash TEXT PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ
);

CREATE INDEX telegram_link_codes_user_id_idx ON telegram_link_codes(user_id);

CREATE TABLE telegram_bot_kv (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE telegram_dm_sent (
    dedupe_key TEXT PRIMARY KEY,
    sent_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX telegram_dm_sent_sent_at ON telegram_dm_sent(sent_at);

CREATE TABLE telegram_report_cards (
    report_id UUID PRIMARY KEY REFERENCES reports(id) ON DELETE CASCADE,
    chat_id BIGINT NOT NULL,
    message_id BIGINT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

ALTER TABLE chat_messages
    ADD COLUMN IF NOT EXISTS telegram_message_id TEXT;

CREATE INDEX IF NOT EXISTS chat_messages_telegram_msg_idx
    ON chat_messages(telegram_message_id) WHERE telegram_message_id IS NOT NULL;
