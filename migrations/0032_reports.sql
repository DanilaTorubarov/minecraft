-- 0032_reports.sql
-- Player and bug reports, submitted from the website (session) and from the
-- game server's /report command (service-token-protected /internal/reports).
--
-- Reports must outlive accounts for moderation, so reporter_user_id is SET NULL
-- on user deletion and reporter_uuid/target_uuid carry no FK, like player_stats.

CREATE TABLE IF NOT EXISTS reports (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    kind TEXT NOT NULL CHECK (kind IN ('bug', 'player', 'other')),
    subject TEXT NOT NULL CHECK (char_length(subject) BETWEEN 1 AND 120),
    body TEXT NOT NULL CHECK (char_length(body) BETWEEN 1 AND 4000),
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'reviewed', 'resolved', 'dismissed')),
    status_note TEXT,
    reporter_user_id BIGINT REFERENCES users(id) ON DELETE SET NULL,
    reporter_uuid TEXT,
    reporter_username TEXT,
    target_uuid TEXT,
    target_username TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- Every report needs a reporter: a website account, or an in-game player.
    CONSTRAINT reports_reporter_present CHECK (
        (reporter_user_id IS NOT NULL)
            OR (reporter_uuid IS NOT NULL AND reporter_username IS NOT NULL)
    ),
    -- A reported player only makes sense on a player report.
    CONSTRAINT reports_target_shape CHECK (
        (kind = 'player' AND target_username IS NOT NULL)
            OR (kind <> 'player' AND target_username IS NULL AND target_uuid IS NULL)
    )
);

CREATE INDEX IF NOT EXISTS reports_status_created ON reports(status, created_at DESC);
CREATE INDEX IF NOT EXISTS reports_reporter_user
    ON reports(reporter_user_id, created_at DESC) WHERE reporter_user_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS reports_reporter_uuid
    ON reports(reporter_uuid, created_at DESC) WHERE reporter_uuid IS NOT NULL;
CREATE INDEX IF NOT EXISTS reports_target_username ON reports(target_username) WHERE target_username IS NOT NULL;
