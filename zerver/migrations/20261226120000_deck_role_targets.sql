-- Per-deck card role targets beside land_target. NULL = the format's default, 0 = the deck wants
-- none. targets_off lists the targets the user turned off ("lands", "ramp", "draw", "removal",
-- "wipes"); a target that is off keeps its number. Additive columns, safe to apply before the new
-- server binary ships; ADD COLUMN leaves the table's owner and grants as they are.
ALTER TABLE decks
    ADD COLUMN ramp_target INTEGER,
    ADD COLUMN draw_target INTEGER,
    ADD COLUMN removal_target INTEGER,
    ADD COLUMN wipe_target INTEGER,
    ADD COLUMN targets_off JSONB NOT NULL DEFAULT '[]'::jsonb;
