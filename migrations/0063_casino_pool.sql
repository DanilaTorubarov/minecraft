CREATE TABLE casino_pool (
    singleton     BOOLEAN     PRIMARY KEY DEFAULT true CHECK (singleton),
    balance       BIGINT      NOT NULL DEFAULT 50000 CHECK (balance >= 0),
    total_wagered BIGINT      NOT NULL DEFAULT 0,
    total_paid    BIGINT      NOT NULL DEFAULT 0,
    total_burned  BIGINT      NOT NULL DEFAULT 0,
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO casino_pool (singleton, balance)
VALUES (true, 50000)
ON CONFLICT DO NOTHING;
