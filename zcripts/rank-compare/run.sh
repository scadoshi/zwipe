#!/usr/bin/env bash
# Puts today's Add pile beside a branch's for a folder of deck lists, one HTML page per deck.
# Two local zervers, main and the branch, each on its own copy of one local database.
#
#   zcripts/rank-compare/run.sh <decks-folder> [candidate-ref] [main-ref]   (defaults: HEAD, origin/main)
#
# It builds committed trees: uncommitted changes aren't part of the candidate.
#
# Env: VERIFY_TEMPLATE_URL (the local database to copy, one that main's migrations match),
# SYNERGY_CSV and SWIPES_CSV (exports the README describes), SIZES (30,60,90), CAP (such as
# removal=3,wipe=0), MAIN_PORT / CAND_PORT (3301 / 3302), RANK_DIR (/tmp/rank-compare), OUT (where
# the pages go), KEEP=1 keeps the databases.
set -euo pipefail
ROOT="$(git rev-parse --show-toplevel)"
HERE="$ROOT/zcripts/rank-compare"
DECKS="${1:?usage: run.sh <decks-folder> [candidate-ref] [main-ref]}"
DECKS="$(cd "$DECKS" && pwd)"
CAND_REF="${2:-HEAD}"
MAIN_REF="${3:-origin/main}"
RANK_DIR="${RANK_DIR:-/tmp/rank-compare}"
OUT="${OUT:-$RANK_DIR/pages}"
MAIN_PORT="${MAIN_PORT:-3301}"
CAND_PORT="${CAND_PORT:-3302}"
. "$ROOT/zcripts/development/stack_common.sh"
started=$SECONDS
step() { echo "[$((SECONDS - started))s] $*"; }

# Everything that can be wrong with the input shows before the builds.
python3 "$HERE/compare.py" --check "$DECKS" --sizes "${SIZES:-30,60,90}" --cap "${CAP:-}"
for file in "${SYNERGY_CSV:-}" "${SWIPES_CSV:-}"; do
  [ -z "$file" ] || [ -r "$file" ] || { echo "can't read $file" >&2; exit 1; }
done

TEMPLATE="$(with_user "$(template_url)")"
require_local "$TEMPLATE"
TEMPLATE_DB="$(db_name "$TEMPLATE")"
ADMIN="$(with_db "$TEMPLATE" postgres)"
SEEDED="zwipe_rank_seed"
psql_admin() { PGOPTIONS="-c client_min_messages=warning" psql "$ADMIN" -v ON_ERROR_STOP=1 -qc "$1"; }

for port in "$MAIN_PORT" "$CAND_PORT"; do
  if (exec 3<>"/dev/tcp/127.0.0.1/$port") 2>/dev/null; then
    echo "port $port is taken; set MAIN_PORT / CAND_PORT" >&2
    exit 1
  fi
done

# Only the servers this run started.
PIDS=()
cleanup() {
  for pid in ${PIDS[@]+"${PIDS[@]}"}; do kill "$pid" 2>/dev/null || true; done
  if [ "${KEEP:-0}" != 1 ]; then
    for db in "$SEEDED" zwipe_rank_main zwipe_rank_cand; do
      psql_admin "drop database if exists $db with (force)" || true
    done
  fi
}
trap cleanup EXIT
mkdir -p "$RANK_DIR"

git -C "$ROOT" fetch -q origin || echo "couldn't fetch origin; using $MAIN_REF as this clone has it" >&2
MAIN_SHA="$(git -C "$ROOT" rev-parse --short "$MAIN_REF^{commit}")"
CAND_SHA="$(git -C "$ROOT" rev-parse --short "$CAND_REF^{commit}")"
for sha in "$MAIN_SHA" "$CAND_SHA"; do
  tree="$RANK_DIR/tree-$sha"
  if [ ! -d "$tree" ]; then
    step "export $sha"
    part="$(mktemp -d "$RANK_DIR/part-XXXXXX")"
    git -C "$ROOT" archive "$sha" | tar -x -C "$part"
    mv "$part" "$tree"
  fi
  if [ ! -x "$RANK_DIR/zerver-$sha" ]; then
    step "build zerver at $sha (waits for the build lock)"
    bash "$HERE/build.sh" "$tree" "$sha" "$RANK_DIR/zerver-$sha"
  fi
done

# migrate <sha> <database url>
migrate() {
  if ! (cd "$RANK_DIR/tree-$1" && DATABASE_URL="$2" sqlx migrate run --source zerver/migrations) \
    >"$RANK_DIR/migrate-$1.out" 2>&1; then
    echo "$1's migrations failed on $(db_name "$2"):" >&2
    tail -5 "$RANK_DIR/migrate-$1.out" >&2
    exit 1
  fi
}

step "copy $TEMPLATE_DB"
others="$(psql "$ADMIN" -Atqc "select count(*) from pg_stat_activity where datname = '$TEMPLATE_DB'")"
if [ "$others" != "0" ]; then
  echo "can't copy $TEMPLATE_DB: $others connection(s) are open on it; close them and rerun" >&2
  exit 1
fi
extra="$({ psql "$TEMPLATE" -Atqc "select version from _sqlx_migrations order by version" 2>/dev/null || true; } |
  extra_migrations "$RANK_DIR/tree-$MAIN_SHA/zerver/migrations")"
if [ -n "$extra" ]; then
  echo "$TEMPLATE_DB ran migrations $MAIN_REF doesn't have: $extra. Point VERIFY_TEMPLATE_URL at a database that matches $MAIN_REF." >&2
  exit 1
fi
psql_admin "drop database if exists $SEEDED with (force)"
psql_admin "create database $SEEDED template \"$TEMPLATE_DB\""
SEEDED_URL="$(with_db "$TEMPLATE" "$SEEDED")"
migrate "$MAIN_SHA" "$SEEDED_URL"
DATABASE_URL="$SEEDED_URL" "$RANK_DIR/tree-$MAIN_SHA/zcripts/development/seed.sh" small --reset >/dev/null

if [ -n "${SYNERGY_CSV:-}" ]; then
  step "load synergy scores from $(basename "$SYNERGY_CSV")"
  psql "$SEEDED_URL" -v ON_ERROR_STOP=1 -q \
    -c "create temp table incoming (oracle_id uuid, commander_name text, payload jsonb)" \
    -c "copy incoming from stdin with (format csv, header)" \
    -c "insert into commander_synergy (oracle_id, commander_name, payload) select * from incoming
        on conflict (oracle_id) do update set payload = excluded.payload, fetched_at = now()" <"$SYNERGY_CSV"
fi
if [ -n "${SWIPES_CSV:-}" ]; then
  step "load everyone's swipe totals from $(basename "$SWIPES_CSV")"
  psql "$SEEDED_URL" -v ON_ERROR_STOP=1 -q \
    -c "truncate commander_card_signal" \
    -c "copy commander_card_signal (commander_oracle_id, card_oracle_id, shown, added, skipped, maybed, removed) from stdin with (format csv, header)" \
    -c "refresh materialized view card_signal_rollup" <"$SWIPES_CSV"
fi

# serve <main|cand> <sha> <port>
serve() {
  local url
  url="$(with_db "$TEMPLATE" "zwipe_rank_$1")"
  step "$1: its own copy, its migrations, zerver on :$3"
  psql_admin "drop database if exists zwipe_rank_$1 with (force)"
  psql_admin "create database zwipe_rank_$1 template $SEEDED"
  migrate "$2" "$url"
  env JWT_SECRET="$(openssl rand -hex 32)" DATABASE_URL="$url" BIND_ADDRESS="127.0.0.1:$3" \
    ALLOWED_ORIGINS="http://rank-compare.localhost" RUST_LOG=info LOG_DIR="$RANK_DIR/logs-$1" \
    RESEND_API_KEY=local-rank-compare RESEND_EMAIL_FROM=support@zwipe.net \
    "$RANK_DIR/zerver-$2" >"$RANK_DIR/$1.out" 2>&1 &
  PIDS+=("$!")
}
serve main "$MAIN_SHA" "$MAIN_PORT"
serve cand "$CAND_SHA" "$CAND_PORT"
for port in "$MAIN_PORT" "$CAND_PORT"; do
  for _ in $(seq 1 60); do curl -sf "http://127.0.0.1:$port/health" >/dev/null && break; sleep 1; done
  curl -sf "http://127.0.0.1:$port/health" >/dev/null || { echo "zerver on :$port didn't come up; see $RANK_DIR/main.out and cand.out" >&2; exit 1; }
done

step "compare"
mkdir -p "$OUT"
RANK_MAIN_DB="$(with_db "$TEMPLATE" zwipe_rank_main)" RANK_CAND_DB="$(with_db "$TEMPLATE" zwipe_rank_cand)" \
  python3 "$HERE/compare.py" "$DECKS" --main "http://127.0.0.1:$MAIN_PORT" --cand "http://127.0.0.1:$CAND_PORT" \
  --main-sha "$MAIN_SHA" --cand-sha "$CAND_SHA" \
  --sizes "${SIZES:-30,60,90}" --cap "${CAP:-}" --swipes-source "${SWIPES_CSV:+real}" --out "$OUT"
step "pages in $OUT"
