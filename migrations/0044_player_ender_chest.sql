ALTER TABLE player_inventory
    ADD COLUMN IF NOT EXISTS ender_chest JSONB;
