-- 0072_private_clan_permissions.sql
-- Per-private-core permissions for clanmates: build/break and opening chests/containers.
ALTER TABLE private_blocks
    ADD COLUMN IF NOT EXISTS clan_can_build BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN IF NOT EXISTS clan_can_containers BOOLEAN NOT NULL DEFAULT false;
