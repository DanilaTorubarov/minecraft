CREATE TABLE mc_password_reset_codes (
    user_id         BIGINT      PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    uuid            TEXT        NOT NULL,
    username        TEXT        NOT NULL,
    challenge_hash  TEXT        NOT NULL UNIQUE,
    code_hash       TEXT        NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at      TIMESTAMPTZ NOT NULL,
    failed_attempts INTEGER     NOT NULL DEFAULT 0
);

CREATE TABLE mc_password_resets (
    id           BIGSERIAL   PRIMARY KEY,
    user_id      BIGINT      NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    uuid         TEXT        NOT NULL,
    username     TEXT        NOT NULL,
    status       TEXT        NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'done', 'failed')),
    error        TEXT,
    requested_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    completed_at TIMESTAMPTZ
);

CREATE INDEX idx_mc_password_resets_pending
    ON mc_password_resets (status, requested_at)
    WHERE status = 'pending';

CREATE INDEX idx_mc_password_resets_uuid
    ON mc_password_resets (uuid, requested_at DESC);
