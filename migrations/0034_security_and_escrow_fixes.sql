-- 1. Allow multiple concurrent per-slot inventory deletions per player without overwriting,
--    survive account unlinking, remove full stack quantities, and link optional mail_parcels.
ALTER TABLE inventory_deletions DROP CONSTRAINT IF EXISTS inventory_deletions_uuid_fkey;
ALTER TABLE inventory_deletions DROP CONSTRAINT IF EXISTS inventory_deletions_pkey;
ALTER TABLE inventory_deletions
    ADD COLUMN IF NOT EXISTS quantity INTEGER NOT NULL DEFAULT 1 CHECK (quantity BETWEEN 1 AND 230),
    ADD COLUMN IF NOT EXISTS parcel_id UUID;
ALTER TABLE inventory_deletions ADD PRIMARY KEY (request_id);
CREATE INDEX IF NOT EXISTS inventory_deletions_uuid_status_idx ON inventory_deletions (uuid, status);

-- 2. Durable queue for private-core fuel crystal withdrawals so Purpur delivers real PDC-tagged items.
CREATE TABLE IF NOT EXISTS private_fuel_deliveries (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    uuid TEXT NOT NULL,
    tier INTEGER NOT NULL CHECK (tier BETWEEN 1 AND 4),
    amount INTEGER NOT NULL CHECK (amount BETWEEN 1 AND 64),
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'done')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS private_fuel_deliveries_uuid_status_idx ON private_fuel_deliveries (uuid, status);
