-- The game's own statistics and advancements, exactly as Minecraft stores them.
CREATE TABLE player_game_progress (
    uuid TEXT PRIMARY KEY,
    stats JSONB NOT NULL DEFAULT '{}'::jsonb,
    advancements JSONB NOT NULL DEFAULT '{}'::jsonb,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- A prefix can run from one colour into another, and move.
ALTER TABLE custom_roles
    ADD COLUMN color_to TEXT,
    ADD COLUMN animation TEXT NOT NULL DEFAULT 'none'
        CHECK (animation IN ('none', 'flow', 'pulse', 'rainbow'));
