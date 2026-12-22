-- 0061_report_comments.sql
-- Two-way report replies/comments synced across Website, Minecraft, Discord, and Telegram.

CREATE TABLE IF NOT EXISTS report_comments (
    id BIGSERIAL PRIMARY KEY,
    report_id UUID NOT NULL REFERENCES reports(id) ON DELETE CASCADE,
    author_role TEXT NOT NULL CHECK (author_role IN ('reporter', 'staff')),
    author_name TEXT NOT NULL,
    author_user_id BIGINT REFERENCES users(id) ON DELETE SET NULL,
    source TEXT NOT NULL DEFAULT 'web' CHECK (source IN ('web', 'game', 'discord', 'telegram')),
    body TEXT NOT NULL CHECK (char_length(body) BETWEEN 1 AND 2000),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS report_comments_report_id_idx
    ON report_comments(report_id, id ASC);

ALTER TABLE discord_report_cards
    ADD COLUMN IF NOT EXISTS last_synced_comment_id BIGINT NOT NULL DEFAULT 0;

ALTER TABLE telegram_report_cards
    ADD COLUMN IF NOT EXISTS last_synced_comment_id BIGINT NOT NULL DEFAULT 0;
