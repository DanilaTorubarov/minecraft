-- One row per in-game shop purchase, keyed by the id the game server chose before
-- asking. A repeated request returns the stored answer instead of charging again.
-- A NULL response is a cancelled request: if it still arrives late, it is refused.
CREATE TABLE purchase_receipts (
    request_id UUID PRIMARY KEY,
    uuid TEXT NOT NULL,
    kind TEXT NOT NULL,
    response TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
