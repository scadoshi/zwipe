#!/usr/bin/env bash
# What the Add pile's ranking terms cost: the deck search over an unfiltered pool, under
# EXPLAIN (ANALYZE, BUFFERS), three ways on one database.
#
#   pooled   the older order, with everyone's swipes in the score
#   idle     the pile's order for a deck that is on pace and has no swipes today
#   lifts    the same with both live terms: what the deck is short on, and today's leans
#
# Prints one full plan for each, then the median planning and execution time over RUNS runs, taken
# in turns so a warming cache favors none of them.
#
#   zcripts/performance/explain_add_pile.sh "$DATABASE_URL"
#   RUNS=21 COMMANDER='Shorikai, Genesis Engine' zcripts/performance/explain_add_pile.sh "$DATABASE_URL"
#
# The database needs the full card catalog and at least one commander with synergy data. The search
# reads no column the card targets added, so it runs with or without that migration.
#
# Read-only: one READ ONLY transaction with a statement timeout. Each statement is a copy of what
# search_scryfall_data_deck_aware builds in zerver/src/lib/outbound/sqlx/card/mod.rs, so change
# `score` and `pile` here when the query there changes.

set -euo pipefail

db=${1:?usage: explain_add_pile.sh DATABASE_URL}
runs=${RUNS:-11}
commander=${COMMANDER:-}
[[ $runs =~ ^[1-9][0-9]*$ ]] || { echo "RUNS must be a whole number above 0" >&2; exit 2; }

out=$(mktemp)
trap 'rm -f "$out"' EXIT

# The score expression. $1 scores, $2 tag weights, $4 land shortfall, $5 role shortfalls, $6 leans.
score() {
  cat <<'SQL'
COALESCE(($1::jsonb ->> LOWER(name))::float8, -10.5
  + 0.4 * LEAST(1.0, (SELECT COALESCE(SUM(($2::jsonb ->> tag)::float8), 0)
                        FROM jsonb_array_elements_text(card_profiles.oracle_tags) tag))
  + 0.05 / (1.0 + COALESCE(latest_cards.edhrec_rank, 1000000) / 1000.0))
SQL
  case $1 in
    pooled) cat <<'SQL'
  + 0.15 * ((COALESCE(sig.net, 0) + 10 * g.rate) / (COALESCE(sig.shown, 0) + 10) - g.rate)
SQL
      ;;
    lifts) cat <<'SQL'
  + (SELECT 0.5 * short + 0.2 * GREATEST(lean, CASE WHEN short > 0 THEN 0 ELSE -1 END)
       FROM (SELECT GREATEST(CASE WHEN latest_cards.type_line ILIKE '%land%' THEN $4::float8 ELSE 0 END,
                             COALESCE(MAX(($5::jsonb ->> role)::float8), 0)) AS short,
                    COALESCE(AVG(COALESCE(($6::jsonb ->> role)::float8, 0)), 0) AS lean
               FROM jsonb_array_elements_text(card_profiles.card_roles) role) lifts)
SQL
      ;;
  esac
}

# The whole search for one variant, as a prepared statement: a page of 25, 24 from the hand and
# one from deep in the pool. $3 is the deck.
pile() {
  local rate=
  [[ $1 != pooled ]] || rate='CROSS JOIN (SELECT (SELECT COALESCE(SUM(net) / NULLIF(SUM(shown), 0), 0)
                                                    FROM card_signal_rollup) AS rate) g'
  echo "PREPARE $1(jsonb, jsonb, uuid, float8, jsonb, jsonb) AS"
  echo "WITH pool AS (SELECT latest_cards.*, row_number() OVER (ORDER BY"
  score "$1"
  cat <<SQL
  DESC, name ASC, latest_cards.id) AS rn,
  hashtext(COALESCE(latest_cards.oracle_id::text, '') || \$3::text) AS shuffle,
  EXISTS (SELECT 1 FROM deck_card_suppressions ret
           WHERE ret.deck_id = \$3 AND ret.oracle_id = latest_cards.oracle_id) AS pool_returned,
  COALESCE(sig.shown, 0) AS pool_shown
  FROM latest_cards
  JOIN card_profiles ON latest_cards.id = card_profiles.scryfall_data_id
  LEFT JOIN card_signal_rollup sig ON sig.card_oracle_id = latest_cards.oracle_id
  $rate
  WHERE TRUE AND NOT EXISTS (
    SELECT 1 FROM deck_card_suppressions dcs
     WHERE dcs.deck_id = \$3 AND dcs.oracle_id = latest_cards.oracle_id
       AND dcs.suppressed_at > now() - make_interval(days => CASE dcs.source WHEN 'removal' THEN 30 ELSE 7 END)))
SELECT * FROM ((SELECT *, 0 AS slice FROM pool
                 ORDER BY pool_returned, (rn - 1) / 25, shuffle, name ASC, id LIMIT 24 OFFSET 0)
     UNION ALL (SELECT *, 1 AS slice FROM pool WHERE rn > 500
                 ORDER BY pool_returned, pool_shown ASC, shuffle, id LIMIT 1 OFFSET 0)) AS combined
ORDER BY slice ASC, pool_returned, (rn - 1) / 25, shuffle, name ASC, id;
SQL
}

# Reads what the server would bind: the commander's scores, the tag weights of its 15 strongest
# cards, and the deck with the most skips (or none). The shortfalls and leans are a half full deck
# with nothing in it that it wants, and a day of mixed swipes.
# A commander with no synergy data stops the script at the first \gset.
inputs() {
  cat <<'SQL'
\set ON_ERROR_STOP on
\set QUIET on
\timing off
BEGIN TRANSACTION READ ONLY;
SET LOCAL statement_timeout = '60s';
SET LOCAL work_mem = '16MB';
SELECT commander_name AS commander, payload::text AS payload
  FROM commander_synergy
 WHERE :'wanted' = '' OR commander_name = :'wanted'
 ORDER BY octet_length(payload::text) DESC, commander_name LIMIT 1 \gset
SELECT jsonb_object_agg(name, score)::text AS scores
  FROM (SELECT LOWER(c ->> 'name') AS name, MAX(COALESCE((c ->> 'synergy')::float8, -10)) AS score
          FROM jsonb_array_elements(:'payload'::jsonb -> 'lists') l,
               jsonb_array_elements(l -> 'cards') c
         GROUP BY 1) s \gset
WITH top AS (SELECT key AS name FROM jsonb_each_text(:'scores'::jsonb)
              ORDER BY value::float8 DESC LIMIT 15),
     cards AS (SELECT DISTINCT oracle_id FROM latest_cards
                WHERE LOWER(name) IN (SELECT name FROM top) AND oracle_id IS NOT NULL),
     tf AS (SELECT oracle_tag, count(*)::float8 AS n FROM card_oracle_tags JOIN cards USING (oracle_id)
             WHERE oracle_tag NOT LIKE 'cycle-%' GROUP BY 1),
     df AS (SELECT oracle_tag, count(*)::float8 AS n FROM card_oracle_tags
             WHERE oracle_tag IN (SELECT oracle_tag FROM tf) GROUP BY 1),
     total AS (SELECT count(DISTINCT oracle_id)::float8 AS n FROM card_oracle_tags),
     weighted AS (SELECT oracle_tag, tf.n * ln(total.n / df.n) AS w
                    FROM tf JOIN df USING (oracle_tag) CROSS JOIN total
                   WHERE df.n < total.n ORDER BY w DESC LIMIT 40)
SELECT COALESCE(jsonb_object_agg(oracle_tag, w / (SELECT sum(w) FROM weighted)), '{}')::text AS weights
  FROM weighted \gset
SELECT COALESCE((SELECT deck_id FROM deck_card_suppressions
                  GROUP BY 1 ORDER BY count(*) DESC, 1 LIMIT 1),
                '00000000-0000-0000-0000-000000000000') AS deck \gset
\set shorts '{"ramp": 0.5, "draw": 0.5, "removal": 0.5, "wipe": 0.5}'
\set leans '{"ramp": 0.2, "draw": 0.1, "removal": -0.1, "burn": -0.2, "mill": -0.3}'
SELECT :'commander' AS commander, count(*) AS cards_in_pool,
       (SELECT count(*) FROM deck_card_suppressions WHERE deck_id = :'deck') AS deck_suppressions
  FROM latest_cards;
SQL
}

run() { # variant, explain options
  echo "EXPLAIN ($2) EXECUTE $1(:'scores', :'weights', :'deck', 0.5, :'shorts', :'leans');"
}

{
  inputs
  for variant in pooled idle lifts; do pile "$variant"; done
  for variant in pooled idle lifts; do
    printf '\\echo\n\\echo == %s ==\n' "$variant"
    run "$variant" 'ANALYZE, BUFFERS, SUMMARY'
  done
  echo '\pset tuples_only on'
  for ((i = 0; i < runs; i++)); do
    for variant in pooled idle lifts; do
      echo "\\echo @$variant"
      run "$variant" 'ANALYZE, TIMING OFF, SUMMARY'
    done
  done
  echo 'COMMIT;'
} | psql "$db" -X -v wanted="$commander" >"$out"

sed '/^@/,$d' "$out"

median() { # variant, "Planning" or "Execution"
  awk -v v="@$1" -v key="$2 Time:" '
    /^@/ { on = ($0 == v) }
    on && index($0, key) { split(substr($0, index($0, key) + length(key)), t, " "); print t[1] }
  ' "$out" | sort -n | awk '{ a[NR] = $1 } END { print NR % 2 ? a[(NR + 1) / 2] : (a[NR / 2] + a[NR / 2 + 1]) / 2 }'
}
printf '\nmedian of %s runs, in ms\n%-8s %10s %10s\n' "$runs" variant planning execution
for variant in pooled idle lifts; do
  printf '%-8s %10s %10s\n' "$variant" "$(median "$variant" Planning)" "$(median "$variant" Execution)"
done
