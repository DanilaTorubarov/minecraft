-- Add restricted Moderator staff role to website accounts.
ALTER TABLE users
    ADD COLUMN IF NOT EXISTS is_moderator BOOLEAN NOT NULL DEFAULT FALSE;
