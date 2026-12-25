-- One queue for everything handed to a player. An item the panel holds travels as
-- `item_bytes`; one only the game server can build (fuel crystals, purchases) as `spec`.
ALTER TABLE market_tasks ADD COLUMN spec JSONB;

-- Fuel that was still waiting in its own queue moves over. The old id goes along: if the
-- crystals were handed over and only the confirmation got lost, the player's save knows it.
INSERT INTO market_tasks (id, uuid, username, kind, quantity, spec)
SELECT md5(d.id::text) || md5('fuel:' || d.id::text), d.uuid,
       COALESCE((SELECT a.username FROM minecraft_accounts a WHERE a.uuid = d.uuid),
                (SELECT s.username FROM player_stats s WHERE s.uuid = d.uuid), ''),
       'deliver', d.amount,
       jsonb_build_object('kind', 'fuel', 'tier', d.tier, 'fuel_delivery', d.id::text)
FROM private_fuel_deliveries d
WHERE d.status = 'pending'
ORDER BY d.created_at;
-- The table stays, empty of work, so that the previous version could still start.
UPDATE private_fuel_deliveries SET status = 'done' WHERE status = 'pending';
