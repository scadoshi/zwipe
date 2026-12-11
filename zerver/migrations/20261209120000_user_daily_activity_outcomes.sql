-- A day's swipe outcomes beside its swipe directions. The usage flush fills
-- them from the same card signals user_week_signal sums, so a day's four
-- counts add up to its week's. Days before this migration read 0.

ALTER TABLE user_daily_activity
    ADD COLUMN added   bigint NOT NULL DEFAULT 0,
    ADD COLUMN skipped bigint NOT NULL DEFAULT 0,
    ADD COLUMN maybed  bigint NOT NULL DEFAULT 0,
    ADD COLUMN removed bigint NOT NULL DEFAULT 0;
