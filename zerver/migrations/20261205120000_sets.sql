-- Every Magic set from Scryfall's set list, kept by zervice's nightly set sync, for the public
-- set catalog. card_count is zervice's own count of distinct cards with a printing in the set,
-- the number a card search filtered to the set returns; scryfall_card_count is Scryfall's count
-- of its printings, variants included. Token and memorabilia sets stay in the table and the
-- catalog query leaves them out.
--
-- Additive only: a new table nothing references, so the running zervice and zerver keep working
-- unchanged until their new binaries ship.
CREATE TABLE IF NOT EXISTS sets (
    code                TEXT        PRIMARY KEY,
    scryfall_id         UUID        NOT NULL,
    name                TEXT        NOT NULL,
    set_type            TEXT        NOT NULL,
    released_at         DATE,
    card_count          INTEGER     NOT NULL DEFAULT 0,
    scryfall_card_count INTEGER     NOT NULL DEFAULT 0,
    icon_svg_uri        TEXT        NOT NULL,
    parent_set_code     TEXT,
    digital             BOOLEAN     NOT NULL DEFAULT false,
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_sets_released_at ON sets (released_at DESC);

-- zervice fills, updates and prunes the table. zcripts/server/sql/zervice_role.sql holds the
-- same grant. A test database has no such role.
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'zervice') THEN
        GRANT SELECT, INSERT, UPDATE, DELETE ON sets TO zervice;
    END IF;
END $$;
