ALTER TABLE users
    ADD COLUMN IF NOT EXISTS locale TEXT NOT NULL DEFAULT 'ru' CHECK (locale IN ('ru', 'en'));

ALTER TABLE pending_registrations
    ADD COLUMN IF NOT EXISTS locale TEXT NOT NULL DEFAULT 'ru' CHECK (locale IN ('ru', 'en'));

ALTER TABLE territory_alerts
    ADD COLUMN IF NOT EXISTS actor TEXT NULL;
