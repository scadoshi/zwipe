-- Whether a lifted foil card draws with its foil effect: on (the default)
-- or off. Every row before the column, and every client that does not send
-- it, reads as 'on'.

ALTER TABLE user_settings
    ADD COLUMN foil_effect text NOT NULL DEFAULT 'on'
        CONSTRAINT user_settings_foil_effect_check
            CHECK (foil_effect IN ('on', 'off'));
