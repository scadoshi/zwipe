-- Finish: the finish of the owner's copy of a deck card, one of the finishes
-- Scryfall says its printing is sold in. A constant default adds the column
-- without a backfill or a table rewrite; the server checks a written finish
-- against the printing's finishes, and a stored 'nonfoil' on a printing sold
-- only in foil or etched reads as that printing's own finish.
ALTER TABLE deck_cards ADD COLUMN finish TEXT NOT NULL DEFAULT 'nonfoil'
    CONSTRAINT deck_cards_finish_check CHECK (finish IN ('nonfoil', 'foil', 'etched'));
