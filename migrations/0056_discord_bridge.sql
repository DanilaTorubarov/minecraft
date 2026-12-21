ALTER TABLE chat_messages
    ADD COLUMN IF NOT EXISTS discord_message_id TEXT;

CREATE INDEX IF NOT EXISTS chat_messages_discord_msg_idx
    ON chat_messages(discord_message_id) WHERE discord_message_id IS NOT NULL;

CREATE TABLE IF NOT EXISTS discord_conversation_threads (
    conversation_id UUID PRIMARY KEY REFERENCES chat_conversations(id) ON DELETE CASCADE,
    thread_id TEXT NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS discord_report_cards (
    report_id UUID PRIMARY KEY REFERENCES reports(id) ON DELETE CASCADE,
    channel_id TEXT NOT NULL,
    message_id TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
