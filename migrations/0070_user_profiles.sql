-- 0070_user_profiles.sql
-- Adds optional web profile avatar (validated PNG/JPEG/WEBP data URL) and short bio.
ALTER TABLE users
    ADD COLUMN IF NOT EXISTS avatar_data_url TEXT,
    ADD COLUMN IF NOT EXISTS bio TEXT NOT NULL DEFAULT '';
