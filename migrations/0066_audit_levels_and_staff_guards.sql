-- Every log entry now says how serious it is and which log it belongs to, so the
-- website, Discord and Telegram can filter it the same way.
ALTER TABLE audit_log
    ADD COLUMN level TEXT NOT NULL DEFAULT 'info' CHECK (level IN ('info', 'warning', 'error')),
    ADD COLUMN category TEXT NOT NULL DEFAULT 'other';

UPDATE audit_log SET category = CASE
    WHEN event LIKE '%anticheat%' THEN 'anticheat'
    WHEN event LIKE 'admin_balance%' OR event LIKE 'admin_bank%' OR event LIKE '%mail%'
         OR event LIKE 'private\_%' THEN 'economy'
    WHEN event LIKE '%password%' OR event LIKE '%email%' OR event LIKE '%session%'
         OR event LIKE '%login%' THEN 'auth'
    WHEN event LIKE '%report%' OR event LIKE '%role%' OR event LIKE '%ban' OR event LIKE '%banned'
         OR event LIKE '%mute' OR event LIKE '%kick' THEN 'moderation'
    WHEN event LIKE '%console%' OR event LIKE '%broadcast%' OR event LIKE '%whitelist%'
         OR event LIKE '%maintenance%' OR event LIKE '%world%' THEN 'server'
    WHEN event LIKE '%link%' THEN 'links'
    ELSE 'other' END;

CREATE INDEX audit_log_category_idx ON audit_log (category, id DESC);
CREATE INDEX audit_log_event_idx ON audit_log (event, id DESC);
CREATE INDEX audit_log_problems_idx ON audit_log (id DESC) WHERE level <> 'info';

-- Who issued a mute, so a moderator cannot lift one set by an admin.
-- No foreign key: the punishment outlives the staff account.
ALTER TABLE player_mutes ADD COLUMN muted_by_user_id BIGINT;

-- The resend pause of the password reset, kept per typed identifier so that an
-- unknown address is answered exactly like a registered one.
CREATE TABLE password_reset_requests (
    identifier_hash TEXT PRIMARY KEY,
    requested_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- The game server's own id for a chat line, so a batch it repeats after a lost
-- answer is stored once.
ALTER TABLE chat_messages ADD COLUMN game_message_id TEXT;
CREATE UNIQUE INDEX chat_messages_game_message_idx ON chat_messages (game_message_id)
    WHERE game_message_id IS NOT NULL;
