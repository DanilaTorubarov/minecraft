-- 0071_clan_levels_and_quests.sql
-- Phase 1 clan overhaul: 5-level progression, hybrid XP, perks, tag colors,
-- pinned announcement, clan avatar, and weekly shared clan quests.

ALTER TABLE clans
    ADD COLUMN IF NOT EXISTS level INTEGER NOT NULL DEFAULT 1 CHECK (level BETWEEN 1 AND 5),
    ADD COLUMN IF NOT EXISTS xp BIGINT NOT NULL DEFAULT 0 CHECK (xp >= 0),
    ADD COLUMN IF NOT EXISTS tag_color TEXT NOT NULL DEFAULT 'default',
    ADD COLUMN IF NOT EXISTS announcement TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS avatar_data_url TEXT,
    ADD COLUMN IF NOT EXISTS activity_xp_snapshot BIGINT NOT NULL DEFAULT 0 CHECK (activity_xp_snapshot >= 0);

ALTER TABLE clan_treasury_log DROP CONSTRAINT IF EXISTS clan_treasury_log_action_check;
ALTER TABLE clan_treasury_log
    ADD CONSTRAINT clan_treasury_log_action_check
    CHECK (action IN ('deposit', 'withdraw', 'upgrade', 'quest_reward'));

CREATE TABLE IF NOT EXISTS clan_quests (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    clan_id UUID NOT NULL REFERENCES clans(id) ON DELETE CASCADE,
    period_key TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('blocks', 'mobs', 'playtime', 'fish', 'coins')),
    title_en TEXT NOT NULL,
    title_ru TEXT NOT NULL,
    target BIGINT NOT NULL CHECK (target > 0),
    baseline BIGINT NOT NULL DEFAULT 0 CHECK (baseline >= 0),
    progress BIGINT NOT NULL DEFAULT 0 CHECK (progress >= 0),
    xp_reward BIGINT NOT NULL DEFAULT 0 CHECK (xp_reward >= 0),
    coin_reward BIGINT NOT NULL DEFAULT 0 CHECK (coin_reward >= 0),
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'completed')),
    completed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (clan_id, period_key, kind)
);

CREATE INDEX IF NOT EXISTS idx_clan_quests_clan_period ON clan_quests(clan_id, period_key);
