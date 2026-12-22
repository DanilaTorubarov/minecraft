-- 0060_news_posts.sql
-- Rich-formatted News Feed posts authored by admins/staff on the website
-- and automatically syndicated to Discord (#новости) and a dedicated Telegram channel (ТГК).

CREATE TABLE IF NOT EXISTS news_posts (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    title TEXT NOT NULL CHECK (char_length(title) BETWEEN 1 AND 180),
    body TEXT NOT NULL CHECK (char_length(body) BETWEEN 1 AND 12000),
    category TEXT NOT NULL DEFAULT 'announcement'
        CHECK (category IN ('update', 'event', 'maintenance', 'announcement')),
    image_url TEXT,
    pinned BOOLEAN NOT NULL DEFAULT false,
    author_user_id BIGINT REFERENCES users(id) ON DELETE SET NULL,
    author_name TEXT NOT NULL,
    discord_channel_id TEXT,
    discord_message_id TEXT,
    discord_synced_at TIMESTAMPTZ,
    telegram_chat_id TEXT,
    telegram_message_id BIGINT,
    telegram_synced_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS news_posts_feed_idx
    ON news_posts(pinned DESC, created_at DESC);
