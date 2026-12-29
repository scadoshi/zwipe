-- Feature access: which account holds which feature, who gave it and until when. One new table
-- nothing else references, so no lock falls on a live one. Additive: the running zerver neither
-- reads nor writes it. zerver reads it and zerver-admin writes it; zervice reads nothing here
-- and gets no grant.

-- One row per grant. feature is a name the server's code knows ('tune'); it has no check here, so
-- a new feature needs no migration. source is who gave it: 'admin' for zerver-admin, 'payment'
-- for a purchase, whose id then goes in external_ref.
-- A grant is live while revoked_at is null and expires_at is null or still ahead. A revoke sets
-- revoked_at and the row stays, so an account's history is kept. A new grant over one that ran
-- out closes the old row the same way first.
-- daily_runs is how many fresh runs a day the grant gives, for a feature that counts runs. Null
-- means the server's free number.
-- The row goes with the account.
CREATE TABLE feature_grants (
    id            UUID        PRIMARY KEY,
    user_id       UUID        NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    feature       TEXT        NOT NULL,
    source        TEXT        NOT NULL CHECK (source IN ('admin', 'payment')),
    granted_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at    TIMESTAMPTZ,
    revoked_at    TIMESTAMPTZ,
    daily_runs    INTEGER     CHECK (daily_runs > 0),
    note          TEXT,
    external_ref  TEXT
);

-- One open grant per account and feature, and the lookup a request makes.
CREATE UNIQUE INDEX feature_grants_open_idx ON feature_grants (user_id, feature)
    WHERE revoked_at IS NULL;
-- Who holds a feature.
CREATE INDEX feature_grants_feature_idx ON feature_grants (feature, granted_at);
