-- Workshop's usage across the whole app. One new table nothing else references, so no lock falls
-- on a live one. Additive: the running zerver neither reads nor writes it. zerver owns and
-- writes it; zervice reads nothing here and gets no grant.

-- One row per model run, and what the monthly cap and the day's pacing add up. It names no
-- account and no deck and references neither, so deleting an account takes nothing off what was
-- spent. run_id is the run's id in tune_runs while that row lives.
-- A row is written as the run is reserved, holding what a run at work counts as, and takes the
-- run's own tokens and cost when it ends. A run lost with its server keeps the held cost.
CREATE TABLE workshop_usage (
    run_id          UUID        PRIMARY KEY,
    feature         TEXT        NOT NULL,
    model           TEXT        NOT NULL,
    tokens_in       INTEGER     NOT NULL DEFAULT 0,
    tokens_out      INTEGER     NOT NULL DEFAULT 0,
    cost_micro_usd  BIGINT      NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- The day's and the month's spend.
CREATE INDEX workshop_usage_created_idx ON workshop_usage (created_at);

-- The runs so far.
INSERT INTO workshop_usage
    (run_id, feature, model, tokens_in, tokens_out, cost_micro_usd, created_at)
SELECT id, feature, model, tokens_in, tokens_out, cost_micro_usd, created_at
FROM tune_runs;
