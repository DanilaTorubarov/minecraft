-- 0073_clan_wars_and_friendly_fire.sql
-- Phase 2 clan overhaul: mutual opt-in clan wars, kill scoreboard, and
-- toggleable friendly-fire protection (off by default = protected).

ALTER TABLE clans
    ADD COLUMN IF NOT EXISTS friendly_fire BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN IF NOT EXISTS war_kills INTEGER NOT NULL DEFAULT 0 CHECK (war_kills >= 0),
    ADD COLUMN IF NOT EXISTS war_deaths INTEGER NOT NULL DEFAULT 0 CHECK (war_deaths >= 0);

CREATE TABLE IF NOT EXISTS clan_war_requests (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    challenger_clan_id UUID NOT NULL REFERENCES clans(id) ON DELETE CASCADE,
    target_clan_id UUID NOT NULL REFERENCES clans(id) ON DELETE CASCADE,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'accepted', 'declined')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (challenger_clan_id <> target_clan_id),
    UNIQUE (challenger_clan_id, target_clan_id)
);

CREATE INDEX IF NOT EXISTS idx_clan_war_requests_target ON clan_war_requests(target_clan_id, status);

CREATE TABLE IF NOT EXISTS clan_war_kills (
    id BIGSERIAL PRIMARY KEY,
    killer_clan_id UUID NOT NULL REFERENCES clans(id) ON DELETE CASCADE,
    victim_clan_id UUID NOT NULL REFERENCES clans(id) ON DELETE CASCADE,
    killer_uuid TEXT NOT NULL,
    killer_username TEXT NOT NULL,
    victim_uuid TEXT NOT NULL,
    victim_username TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_clan_war_kills_killer_clan ON clan_war_kills(killer_clan_id, id DESC);
CREATE INDEX IF NOT EXISTS idx_clan_war_kills_victim_clan ON clan_war_kills(victim_clan_id, id DESC);
