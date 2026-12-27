-- 0074_clan_chat.sql
-- Phase 3 clan overhaul: dedicated /cc clan chat bridged between Minecraft,
-- website, and a per-clan Discord thread (5-second slowmode).

ALTER TABLE clans
    ADD COLUMN IF NOT EXISTS discord_thread_id BIGINT;

CREATE TABLE IF NOT EXISTS clan_chat_messages (
    id BIGSERIAL PRIMARY KEY,
    clan_id UUID NOT NULL REFERENCES clans(id) ON DELETE CASCADE,
    sender_uuid TEXT,
    sender_username TEXT NOT NULL,
    source TEXT NOT NULL DEFAULT 'web' CHECK (source IN ('web', 'game', 'discord')),
    body TEXT NOT NULL,
    discord_synced BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_clan_chat_clan_id ON clan_chat_messages(clan_id, id DESC);
CREATE INDEX IF NOT EXISTS idx_clan_chat_discord_unsynced ON clan_chat_messages(discord_synced, id ASC)
    WHERE discord_synced = false;
