-- Tune's Adds: what a player did with a suggested card to add. tune_events.action already
-- allows 'cut', 'keep', 'undo' and 'more'; Adds writes 'add' and 'skip' too, and shares 'undo'
-- and 'more'. The check on the column is replaced by one that allows all six.
-- Additive: every row already stored passes the new check, and the running zerver writes only
-- the four old values. No table, index or column is created or rebuilt, and ownership doesn't
-- change. Postgres reads tune_events once to validate the new check, under a lock that holds
-- for that read; the table has a row per swipe of a Tune suggestion.
ALTER TABLE tune_events
    DROP CONSTRAINT tune_events_action_check,
    ADD CONSTRAINT tune_events_action_check
        CHECK (action IN ('cut', 'keep', 'undo', 'more', 'add', 'skip'));
