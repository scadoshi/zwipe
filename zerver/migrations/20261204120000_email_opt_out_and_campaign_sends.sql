-- Two new tables nothing else references, so no lock falls on a live one. zerver owns and writes
-- them; zervice reads nothing here.

-- An account that asked to stop the occasional emails Scotty sends about Zwipe. Account email
-- (verification, password reset, change notices) ignores it. The row goes with the account.
CREATE TABLE email_opt_out (
    user_id       UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    opted_out_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- One row per account a campaign email was sent, or is being sent, to. zerver-admin claims the
-- row as pending before it sends and marks it sent or failed after, so a rerun skips every account
-- with a pending or sent row and an email is never sent twice, even after a crash mid-send.
CREATE TABLE email_campaign_send (
    campaign    TEXT NOT NULL,
    user_id     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    status      TEXT NOT NULL CHECK (status IN ('pending', 'sent', 'failed')),
    claimed_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    sent_at     TIMESTAMPTZ,
    PRIMARY KEY (campaign, user_id)
);
