-- 0059_unified_reports.sql
-- Unify reports across Website, Minecraft game, Discord, and Telegram.
-- Adds source and external reporter IDs, tracks last synced card status/note
-- for automatic Discord/Telegram card updates, and tracks in-game status notifications.

ALTER TABLE reports
    ADD COLUMN IF NOT EXISTS source TEXT NOT NULL DEFAULT 'web'
    CHECK (source IN ('web', 'game', 'discord', 'telegram'));

ALTER TABLE reports
    ADD COLUMN IF NOT EXISTS reporter_discord_id TEXT;

ALTER TABLE reports
    ADD COLUMN IF NOT EXISTS reporter_telegram_id BIGINT;

-- Backfill existing in-game reports created before the source column existed.
UPDATE reports
SET source = 'game'
WHERE reporter_user_id IS NULL
  AND reporter_uuid IS NOT NULL
  AND source = 'web';

ALTER TABLE reports DROP CONSTRAINT IF EXISTS reports_reporter_present;
ALTER TABLE reports ADD CONSTRAINT reports_reporter_present CHECK (
    (reporter_user_id IS NOT NULL)
    OR (reporter_uuid IS NOT NULL AND reporter_username IS NOT NULL)
    OR (reporter_discord_id IS NOT NULL)
    OR (reporter_telegram_id IS NOT NULL)
);

CREATE INDEX IF NOT EXISTS reports_reporter_discord
    ON reports(reporter_discord_id, created_at DESC)
    WHERE reporter_discord_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS reports_reporter_telegram
    ON reports(reporter_telegram_id, created_at DESC)
    WHERE reporter_telegram_id IS NOT NULL;

ALTER TABLE discord_report_cards
    ADD COLUMN IF NOT EXISTS last_synced_status TEXT NOT NULL DEFAULT 'open';

ALTER TABLE discord_report_cards
    ADD COLUMN IF NOT EXISTS last_synced_note TEXT;

ALTER TABLE telegram_report_cards
    ADD COLUMN IF NOT EXISTS last_synced_status TEXT NOT NULL DEFAULT 'open';

ALTER TABLE telegram_report_cards
    ADD COLUMN IF NOT EXISTS last_synced_note TEXT;

CREATE TABLE IF NOT EXISTS game_report_notifications_sent (
    dedupe_key TEXT PRIMARY KEY,
    sent_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS game_report_notifications_sent_at
    ON game_report_notifications_sent(sent_at);
