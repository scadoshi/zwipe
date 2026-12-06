-- Finish mismatch: how many deck cards store a finish their printing isn't sold in?
--
-- The finish column was added with a constant 'nonfoil' default, so a row on a printing sold
-- only in foil or etched stores 'nonfoil' until someone sets it. Both clients read such a row as
-- the printing's own finish (CardFinish::or_default_for), so nobody sees it; this sizes a
-- possible one-time cleanup.
--
-- Run it on the server:
--   sudo -u postgres psql zwipe -f zcripts/metrics/finish_mismatch.sql
--
-- Read-only: one READ ONLY transaction with a statement timeout, SELECT only. No user or deck is
-- printed.

\set ON_ERROR_STOP on
\set QUIET on
\pset border 2
\timing off

BEGIN TRANSACTION READ ONLY;
SET LOCAL statement_timeout = '60s';

\echo '── totals ──'
SELECT count(*) FILTER (WHERE NOT (dc.finish = ANY (sd.finishes))) AS mismatched_rows,
       count(DISTINCT dc.deck_id) FILTER (WHERE NOT (dc.finish = ANY (sd.finishes))) AS decks,
       count(*) AS all_rows
FROM deck_cards dc
JOIN scryfall_data sd ON sd.id = dc.scryfall_data_id;

\echo '── by stored finish and what the printing is sold in ──'
SELECT dc.finish AS stored,
       array_to_string(sd.finishes, ',') AS sold_in,
       count(*) AS rows
FROM deck_cards dc
JOIN scryfall_data sd ON sd.id = dc.scryfall_data_id
WHERE NOT (dc.finish = ANY (sd.finishes))
GROUP BY 1, 2
ORDER BY rows DESC;

COMMIT;
