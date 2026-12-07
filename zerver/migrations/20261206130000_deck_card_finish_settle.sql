-- Settles every stored finish on one its printing is sold in. The finish column
-- arrived with a constant 'nonfoil' default, so rows from before it hold
-- 'nonfoil' on printings sold only in foil or etched. Reads already show those
-- as the printing's default (DeckCard::shown_finish); this writes that same
-- finish, so nothing anyone sees changes, and a client that sends a row's
-- stored finish back gets the copy the printing comes in.
--
-- The default follows CardFinish::default_in: nonfoil where the printing is sold
-- in it, else foil, else etched. A printing that lists no finish keeps its row's
-- nonfoil, so a rerun matches nothing. updated_at is left alone: no trigger
-- reads it, and the copy each row shows stays the same.
UPDATE deck_cards dc
SET finish = CASE
        WHEN 'nonfoil' = ANY (sd.finishes) THEN 'nonfoil'
        WHEN 'foil' = ANY (sd.finishes) THEN 'foil'
        ELSE 'etched'
    END
FROM scryfall_data sd
WHERE sd.id = dc.scryfall_data_id
    AND cardinality(sd.finishes) > 0
    AND NOT (dc.finish = ANY (sd.finishes));
