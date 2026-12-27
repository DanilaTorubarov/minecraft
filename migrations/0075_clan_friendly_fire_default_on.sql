-- Enable friendly fire by default for new and existing clans.
-- Private clan permissions (clan_can_build, clan_can_containers) remain false by default.
ALTER TABLE clans ALTER COLUMN friendly_fire SET DEFAULT true;
UPDATE clans SET friendly_fire = true;
