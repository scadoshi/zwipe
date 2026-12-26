-- Per-deck card role targets beside land_target. NULL = the format's default, 0 = the deck wants
-- none. Additive nullable columns, safe to apply before the new server binary ships; ADD COLUMN
-- leaves the table's owner and grants as they are.
ALTER TABLE decks
    ADD COLUMN ramp_target INTEGER,
    ADD COLUMN draw_target INTEGER,
    ADD COLUMN removal_target INTEGER,
    ADD COLUMN wipe_target INTEGER;
