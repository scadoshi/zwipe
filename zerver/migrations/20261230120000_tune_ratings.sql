-- Tune: what a player thought of one suggestion. One new table nothing else references, so no
-- lock falls on a live one. Additive: the running zerver neither reads nor writes it. zerver
-- owns and writes it; zervice reads nothing here and gets no grant.

-- One row per suggestion rated: the cut of card scryfall_data_id in run run_id, as the run's
-- answer names it. A run belongs to one account, so the pair is one rating a player a
-- suggestion, and rating it again replaces the row.
-- verdict is 'up' or 'down'. reason is why a player marked it down, a name the server's code
-- knows ('wrong_about_card', 'good_in_deck', 'reason_unclear'); it has no check here, so a new
-- reason needs no migration. note is the player's own words: plain text, no control
-- characters, 280 characters at most, which the server holds before it writes. It is read by
-- people only and goes into no prompt.
-- rated_at is when the rating was last given.
-- The row goes with its run, and so with the account.
CREATE TABLE tune_ratings (
    run_id            UUID        NOT NULL REFERENCES tune_runs(id) ON DELETE CASCADE,
    scryfall_data_id  UUID        NOT NULL,
    verdict           TEXT        NOT NULL CHECK (verdict IN ('up', 'down')),
    reason            TEXT,
    note              TEXT        CHECK (char_length(note) <= 280),
    rated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (run_id, scryfall_data_id)
);

-- The newest ratings, for reading them.
CREATE INDEX tune_ratings_rated_idx ON tune_ratings (rated_at);
