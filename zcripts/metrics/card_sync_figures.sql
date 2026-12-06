-- Card sync figures for zwipe.net's About page: printings, unique cards, sets.
-- Read-only. Run on zerver: psql "$DATABASE_URL" -f zcripts/metrics/card_sync_figures.sql
SELECT
    (SELECT count(*) FROM scryfall_data) AS printings,
    (SELECT count(*) FROM latest_cards)  AS unique_cards,
    (SELECT count(*) FROM sets)          AS sets;
