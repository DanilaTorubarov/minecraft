ALTER TABLE private_blocks
    DROP CONSTRAINT IF EXISTS private_blocks_radius_check;

ALTER TABLE private_blocks
    ALTER COLUMN radius SET DEFAULT 8,
    ADD CONSTRAINT private_blocks_radius_check
        CHECK (radius IN (8, 16, 32, 40, 48, 64, 80, 96, 120, 128, 160, 200, 240));
