-- Pocket coins that dropped with the head of a player killed by another player.
-- The id is chosen by the game server and written on the head, so a repeated
-- request never takes or pays the coins twice.
CREATE TABLE head_drops (
    id UUID PRIMARY KEY,
    victim_uuid TEXT NOT NULL,
    killer_uuid TEXT NOT NULL,
    amount BIGINT NOT NULL CHECK (amount >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    claimed_by TEXT,
    claimed_at TIMESTAMPTZ
);
CREATE INDEX head_drops_unclaimed ON head_drops (created_at) WHERE claimed_by IS NULL;
