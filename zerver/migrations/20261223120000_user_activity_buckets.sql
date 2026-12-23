-- A user's swipes, searches and swipe outcomes per 15 minutes of UTC, so the Activity screen and
-- Home can group them into days in the viewer's own time zone when they read. Every zone offset
-- is a multiple of 15 minutes. The usage flush writes these beside user_daily_activity, which it
-- keeps writing.
--
-- Additive only: two new tables nothing shipped reads, so the running zerver keeps working
-- unchanged until its new binary ships.
CREATE TABLE IF NOT EXISTS user_activity_buckets (
    user_id      UUID        NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    bucket       TIMESTAMPTZ NOT NULL,
    swipes_right BIGINT      NOT NULL DEFAULT 0,
    swipes_left  BIGINT      NOT NULL DEFAULT 0,
    swipes_up    BIGINT      NOT NULL DEFAULT 0,
    swipes_down  BIGINT      NOT NULL DEFAULT 0,
    searches     BIGINT      NOT NULL DEFAULT 0,
    added        BIGINT      NOT NULL DEFAULT 0,
    skipped      BIGINT      NOT NULL DEFAULT 0,
    maybed       BIGINT      NOT NULL DEFAULT 0,
    removed      BIGINT      NOT NULL DEFAULT 0,
    PRIMARY KEY (user_id, bucket)
);

-- The first UTC date read from the buckets; days before it are read from user_daily_activity,
-- so nothing counts twice. It is the day after this migration runs, because the server that
-- fills the buckets starts some minutes after it.
CREATE TABLE IF NOT EXISTS user_activity_cutover (
    only_row BOOLEAN PRIMARY KEY DEFAULT true CHECK (only_row),
    day      DATE    NOT NULL
);

INSERT INTO user_activity_cutover (day)
VALUES ((now() AT TIME ZONE 'UTC')::date + 1)
ON CONFLICT (only_row) DO NOTHING;

-- zervice prunes old buckets by their age alone. zcripts/server/sql/zervice_role.sql holds the
-- same grant. A test database has no such role.
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'zervice') THEN
        GRANT DELETE ON user_activity_buckets TO zervice;
        GRANT SELECT (bucket) ON user_activity_buckets TO zervice;
    END IF;
END $$;
