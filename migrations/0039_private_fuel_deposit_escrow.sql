-- 0039_private_fuel_deposit_escrow.sql
-- Tie pending private-block fuel deposits to confirmed inventory deletions so
-- fuel is credited ONLY after the game server deletes the crystal and never on conflict.
ALTER TABLE inventory_deletions
    ADD COLUMN IF NOT EXISTS fuel_block_index INTEGER CHECK (fuel_block_index BETWEEN 1 AND 3),
    ADD COLUMN IF NOT EXISTS fuel_tier INTEGER CHECK (fuel_tier BETWEEN 1 AND 4);
