-- Nord, Monokai Pro Ristretto, Vantablack, Matte Black and Miasma have no
-- light mode. Rows that hold one of them in light move to dark, then the
-- check refuses the pair, whatever writes it.

UPDATE user_settings
SET dark_mode = true
WHERE NOT dark_mode
  AND theme IN ('matte-black', 'miasma', 'monokai-pro-ristretto', 'nord', 'vantablack');

ALTER TABLE user_settings
    ADD CONSTRAINT user_settings_dark_only_theme_check
        CHECK (
            dark_mode
            OR theme NOT IN ('matte-black', 'miasma', 'monokai-pro-ristretto', 'nord', 'vantablack')
        );
