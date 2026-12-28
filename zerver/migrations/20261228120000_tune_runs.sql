-- Tune: what a model said about a deck, and what the player did with it. Two new tables nothing
-- else references, so no lock falls on a live one. Additive: the running zerver neither reads
-- nor writes them. zerver owns and writes both; zervice reads nothing here and gets no grant.

-- One row per model run. It serves four things: the saved answer for a deck that hasn't changed
-- (deck, deck_fingerprint, prompt_version, model), the account's runs per UTC day, the whole
-- app's spend per UTC month (cost_micro_usd, millionths of a US dollar), and the quality log.
-- A run is written as 'pending' before the model is called and becomes 'ok' or 'failed' after.
-- answer is the checked answer: the plan, the cuts that held up, and notes on what was dropped.
-- The row goes with the account. It outlives its deck, so deleting a deck gives back no runs.
CREATE TABLE tune_runs (
    id                UUID        PRIMARY KEY,
    user_id           UUID        NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    deck_id           UUID        REFERENCES decks(id) ON DELETE SET NULL,
    feature           TEXT        NOT NULL,
    deck_fingerprint  TEXT        NOT NULL,
    prompt_version    TEXT        NOT NULL,
    model             TEXT        NOT NULL,
    tokens_in         INTEGER     NOT NULL DEFAULT 0,
    tokens_out        INTEGER     NOT NULL DEFAULT 0,
    cost_micro_usd    BIGINT      NOT NULL DEFAULT 0,
    answer            JSONB,
    status            TEXT        NOT NULL CHECK (status IN ('pending', 'ok', 'failed')),
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- The account's runs today.
CREATE INDEX tune_runs_user_created_idx ON tune_runs (user_id, created_at);
-- The month's spend.
CREATE INDEX tune_runs_created_idx ON tune_runs (created_at);
-- The saved answer for a deck.
CREATE INDEX tune_runs_saved_idx ON tune_runs (deck_id, deck_fingerprint) WHERE status = 'ok';

-- What the player did with one cut of a run: 'cut', 'keep', 'undo', or 'more' for opening the
-- full reason. scryfall_data_id is the cut's card as the run's answer names it.
CREATE TABLE tune_events (
    id                BIGINT      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    run_id            UUID        NOT NULL REFERENCES tune_runs(id) ON DELETE CASCADE,
    scryfall_data_id  UUID        NOT NULL,
    action            TEXT        NOT NULL CHECK (action IN ('cut', 'keep', 'undo', 'more')),
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX tune_events_run_idx ON tune_events (run_id);
