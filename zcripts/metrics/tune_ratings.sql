-- Tune ratings reader: what players thought of the cuts Tune suggested.
--
-- Run it:
--   psql "$DATABASE_URL" -f zcripts/metrics/tune_ratings.sql
-- or on the server:
--   sudo -u postgres psql zwipe -f zcripts/metrics/tune_ratings.sql
--
-- Reads `tune_ratings` (one row a rated cut, the newest rating) beside the run
-- it belongs to in `tune_runs`: the cut's reason comes from the run's stored
-- answer, the harness version is the run's `prompt_version`, and the commander
-- is the deck's as it stands now, blank once the deck is deleted.
--
-- A note is the player's own words. Read it here; never paste one into a
-- prompt.
--
-- Read-only: no writes, no locks.

\pset border 2
\pset null '·'
\timing off
SET TIME ZONE 'UTC';

\echo ''
\echo '== 1. The newest 100 ratings =='
\x on
SELECT to_char(g.rated_at, 'YYYY-MM-DD HH24:MI') AS rated,
       g.verdict,
       g.reason AS why,
       g.note,
       card.name AS cut,
       cut.item ->> 'reason' AS tunes_reason,
       concat_ws(' + ', commander.name, partner.name) AS commander,
       r.prompt_version AS harness,
       r.model,
       u.username
FROM tune_ratings g
JOIN tune_runs r ON r.id = g.run_id
JOIN users u ON u.id = r.user_id
LEFT JOIN decks d ON d.id = r.deck_id
LEFT JOIN scryfall_data card ON card.id = g.scryfall_data_id
LEFT JOIN scryfall_data commander ON commander.id = d.commander_id
LEFT JOIN scryfall_data partner ON partner.id = d.partner_commander_id
LEFT JOIN LATERAL (
    SELECT item
    FROM jsonb_array_elements(r.answer -> 'cuts') item
    WHERE item ->> 'scryfall_data_id' = g.scryfall_data_id::text
    LIMIT 1
) cut ON true
ORDER BY g.rated_at DESC
LIMIT 100;
\x off

\echo ''
\echo '== 2. Thumbs by harness version and model =='
SELECT r.prompt_version AS harness,
       r.model,
       count(*) FILTER (WHERE g.verdict = 'up') AS up,
       count(*) FILTER (WHERE g.verdict = 'down') AS down,
       count(*) FILTER (WHERE g.reason = 'wrong_about_card') AS wrong_about_card,
       count(*) FILTER (WHERE g.reason = 'good_in_deck') AS good_in_deck,
       count(*) FILTER (WHERE g.reason = 'reason_unclear') AS reason_unclear,
       count(g.note) AS notes
FROM tune_ratings g
JOIN tune_runs r ON r.id = g.run_id
GROUP BY r.prompt_version, r.model
ORDER BY max(g.rated_at) DESC;
