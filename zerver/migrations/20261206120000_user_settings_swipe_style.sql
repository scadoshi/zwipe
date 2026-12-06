-- How a swipe stack's top card moves: dynamic (the default) or classic.
-- Every row before the column, and every client that does not send it, reads
-- as 'dynamic'.

ALTER TABLE user_settings
    ADD COLUMN swipe_style text NOT NULL DEFAULT 'dynamic'
        CONSTRAINT user_settings_swipe_style_check
            CHECK (swipe_style IN ('dynamic', 'classic'));
