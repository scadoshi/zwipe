# Rank compare

Shows what a ranking change does to real decks. It gives each deck list to two local zervers, `origin/main` and a branch, asks both for the Add pile, and writes one HTML page per deck with today's order beside the new one.

```bash
SYNERGY_CSV=~/synergy.csv zcripts/rank-compare/run.sh ~/decks feat/next-card-ranking
```

Pages land in `/tmp/rank-compare/pages`. The options are at the top of `run.sh`.

## Deck lists

One `.txt` per deck, as Moxfield or Archidekt exports it. The commander has to be marked: a `Commander` section, Archidekt's `[Commander]` category, or a line such as `Commander: Shorikai, Genesis Engine`. A `Format: modern` line sets another format. Sideboards and maybeboards are left out.

Each list is cut to 30, 60 and 90 cards (`SIZES`), so the page shows the pile at each stage of building. The cut picks cards by a hash of their names: it's the same every run, and the 30 are part of the 60. `CAP=removal=3,wipe=0` keeps a cut deck short of something on purpose.

A `.swipes` file with the same name plays swipes on both sides, then compares again:

```
skip 8 wipe
add 3 ramp
skip Cyclonic Rift
```

A count and a role takes that many of the role's cards from the top of today's order. `example/` has one of each file.

## What it needs

- Python 3, `psql`, `sqlx` and cargo. The builds wait for the machine's build lock, and a commit builds once.
- A local database with the full card catalog, migrated no further than main: `zerver/.env`'s, or `VERIFY_TEMPLATE_URL`. It copies that database and never writes to it. Nothing may be connected to it during the copy.
- Synergy scores for every commander. Without them the pile has no order, so it stops and names the ones that are missing. The synergy worker fills these in production. To bring some over, run this against production (read only) and pass the file as `SYNERGY_CSV`:

  ```sql
  \copy (select oracle_id, commander_name, payload from commander_synergy where commander_name ~ '^(Isshin, Two|Satya, Aether|Shorikai, Genesis)') to 'synergy.csv' csv header
  ```

- Optional: everyone's swipe totals, as `SWIPES_CSV`. A local database holds only the seed's few, so without this today's order misses the pull real swipes give it. The totals carry no user ids:

  ```sql
  \copy (select commander_oracle_id, card_oracle_id, shown, added, skipped, maybed, removed from commander_card_signal) to 'swipes.csv' csv header
  ```

It only talks to this machine: any other host is refused, for the servers and the databases.

## Reading a page

- **In rank order** is the order before the shuffle. zerver deals in shuffled hands of 25 and can't be asked for the order inside one, so in its throwaway databases the script replaces the division that cuts the hands, which makes every hand one card. The query is zerver's own. Each order is checked against the hand the app would get, and the run stops if they disagree.
- **As the app deals it** is the real first page, shuffled, with the card zerver slips in from deep in the pool. Both sides hold the deck under the same id, so they shuffle the same way.
- "Where it should be by now" is the target times how full the deck is. The defaults are repeated in `orders.py`, since a deck reply doesn't carry them.

## What it can't show

- Scores. The page has places, not the points behind them.
- Places past 250, the most one search returns. A card from further down reads as "new".
- A user's own settings, such as hidden Universes Beyond sets, saved filters and MVPs.

## Tests

```bash
python3 -m unittest discover -s zcripts/rank-compare
```
