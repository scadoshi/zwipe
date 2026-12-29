# Metrics Scripts

Read-only usage reports you run against the production database, then paste the output back to Claude for analysis. No instrumentation, no dashboards: one big overview plus small single-topic scripts for quick checks.

## What we capture

| Table | What it holds |
|---|---|
| `users` | registrations, email verification, lockouts, `last_active_at`, `first_swiped_at` |
| `decks` (`first_completed_at`) | decks built + whether they reached a valid state |
| `deck_cards` (`board`) | card contents per deck: deck / maybeboard / sideboard |
| `user_lifetime_counters` | per-user totals: swipes (R/L/U/D), searches, decks; `updated_at` = last counter write (use `users.last_active_at` for last-active) |
| `user_daily_activity` | per-user, per-day swipe + search counts (drives DAU/WAU/MAU) |
| `user_events` | sparse log: `register`, `login`, `refresh`, `logout`, `deck_created`, `deck_completed`, `first_swipe`, `tune_want_more` (out of Tune runs and asked for more, once a UTC day) |
| `user_audit_log` | auth timeline: `username_changed`, `email_changed`, `password_changed`, `login`, `refresh`, `logout` |
| `anonymous_events` | pre-auth funnel: `app_opened`, `register_viewed`, `register_submitted` per random session UUID (no identity) |
| `commander_card_signal` | global (commander, card) tallies: shown / added / skipped / maybed / removed |
| `user_card_signal` | per-user mirror of the commander signal |
| `user_week_signal` / `user_week_facet_signal` | per-user weekly counters + adds by category / color (Monday UTC weeks) |
| `deck_card_suppressions` | durable per-deck skips (`skip` / `removal` provenance, 5,000 cap per deck) |
| `tune_runs` / `tune_events` / `tune_ratings` | Tune: each model run with its answer and cost, what the player did with each cut, and the thumbs up or down, reason and note a player gave a cut (one rating a cut, the newest) |
| `client_errors` | handled errors shown to users (1.7.4+): screen/component/action breadcrumbs, kind, message, dedupe count; anonymous, 90-day retention |
| `crash_reports` | panics (1.7.4+): one row per crash_id, panic message with file:line; anonymous, 90-day retention |

## The scripts

| Script | Question it answers | Cadence |
|---|---|---|
| `pulse.sql` | What happened in the last day or two? | Daily-ish |
| `overview.sql` | Full state of the world, 16 sections | Weekly / before decisions |
| `retention.sql` | Do deck-builders come back on a later day? | Weekly |
| `swipes.sql` | How deep, how picky, how habitual is swiping? | Weekly |
| `funnel.sql` | Where do people drop off before registering and signing in? | After a build with funnel events ships |
| `signal.sql` | Is the suggestion-signal substrate filling in? What does it say? | Before Phase 3 (ranking) work |
| `swipe-memory.sql` | Are durable skips used? Any deck near the 5k cap? | Occasional |
| `errors.sql` | What's breaking for users in the field? Any contract drift? | After each release, then weekly |
| `platforms.sql` | Who is on iOS, Android and the web: users, new users, usage and the signup funnel by platform | Weekly |
| `zervice.sql` | Is the nightly job running, how long does it take, and what does it leave in the database? | Weekly, or after a sync looks off |
| `totals_check.sql` | Why would the public lifetime totals on Home go down? The API's totals and their parts, the retire trigger, write statistics, the biggest accounts, and counter rows lower than their own records | When the totals look wrong |
| `card_signal_size.sql` | What would per-card swipe numbers cost? The swipe signal tables' rows and sizes, rows per card, writes per day, timed rollup aggregates, and size estimates for a per-card table and a per-card index | Before building the card screen's metrics |
| `tune_ratings.sql` | What do players think of Tune's suggestions? The newest ratings with the cut, its reason, the deck's commander, the harness version and the player's note, then thumbs up and down by harness version | After a Tune change, then weekly |
| `themes.sql` | Which themes and light/dark modes do people use, overall and among users active in the last 30 days? | Before trimming themes |
| `commander_search_check.sql` | Why does search/commanders hit its 10s statement timeout under load? The memory and timeout settings, cache hit rates for the database and the tables the search reads, the commander pool it ranks, its times from pg_stat_statements (when installed) and what is running now | When the commander swipe stack shows Couldn't load cards, or zerver logs statement timeouts |
| `jit_check.sql` | Does Postgres spend longer compiling zerver's per-user queries (JIT) than running them? The JIT settings, then fetch_profiled_decks for the user with the most decks, as configured and with JIT off | Before turning JIT off for zerver (631) |
| `oracle_tags_check.sql` | Why is the Activity screen's Oracle tags panel empty while Card roles has data? The tag columns across the catalog, the nightly steps that write them, and for one account (`-v who=<username>`, never printed) how many swiped cards carry tags, how many tags pass the bar of 10, where its swipes went and the daily signal budget | When the Oracle tags panel looks wrong |
| `finish_mismatch.sql` | How many deck cards store a finish their printing isn't sold in (the 'nonfoil' default on foil-only printings)? Totals, then by stored finish and sold finishes | Before deciding on a finish cleanup |

All of them are **read-only** (no writes, no locks) and print `── header ──` sections so the output is self-describing. Run any of them the same way:

```bash
# On the server (simplest):
sudo -u postgres psql zwipe -f zcripts/metrics/<script>.sql

# Or anywhere with the connection string (same DATABASE_URL as zerver/.env):
psql "$DATABASE_URL" -f zcripts/metrics/<script>.sql

# Capture to a file you can paste back wholesale:
sudo -u postgres psql zwipe -f zcripts/metrics/pulse.sql > /tmp/zwipe-pulse.txt
```

### The loop

1. Run the script that matches your question (`pulse.sql` if you just want a heartbeat).
2. Paste the full output back to Claude.
3. Claude reads it section-by-section and tells you what people are actually doing, then we decide what to dig into with a follow-up query.

## Script details

### `pulse.sql`: the heartbeat

Today vs yesterday, the last 7 days (registrations, actives, volume), the last 10 registrations with what each account did since, the event log over 48h, and a 48h glance at the pre-auth funnel. Small enough to run every morning.

### `overview.sql`: one-shot usage report

Sixteen labeled sections in one run: snapshot, registrations, activation funnel, DAU/WAU/MAU, recency, daily volume, swipe-direction mix, engagement distribution, top users, deck counts/completion/size, format popularity, top commanders, top cards, board usage, and account activity.

### `retention.sql`: repeat deck-builders

"Retention" = did a builder come back on a *later day* to build again. Derived purely from `decks.created_at` (distinct UTC build days per user), so it's real for every user regardless of app build. **Re-run weekly** and watch the `repeat_builders` / `repeat_pct` numbers move. Shows a per-builder timeline and a return-gap distribution.

### `swipes.sql`: the shape of swipe activity

Session depth (swipes per active user-day, median/p90 + buckets), weekly add-rate trend (right / decisive swipes; falling means pickier users or a serve running dry), undo rate per day vs the lifetime baseline (spikes after a release = accidental-swipe regression), per-user selectivity distribution (collectors vs curators, min 20 decisive swipes), consecutive-day streaks (longest-ever distribution + live streaks), and swipes per completed deck (effort-to-value; falling across cohorts = suggestion quality improving).

### `funnel.sql`: pre-auth registration funnel

App opened → register viewed → register submitted (distinct anonymous sessions), then accounts created (from `users`) and how many of those new accounts have signed in (a `login` row in `user_events`). Register is verify-first and starts no session, so the first login is the real end of the funnel. Sessions carry no identity, so the account steps are counted alongside, never joined. Accounts created before verify-first (2026-10-23) got their session at register, so windows reaching back past that date undercount the signed-in step. Also: open-to-submit time (median / p90) and submit-retry distribution (form friction). Empty until the `anonymous_events` migration and an instrumented client build are both live.

### `signal.sql`: suggestion-signal health

Substrate size (pairs, commanders, impression totals), commanders with the most signal, strongest keeps and strongest passes (min 5 impressions), weekly signal volume, and facet adds by category / color. Run before starting suggestion-signal **Phase 3 (ranking)** to judge whether there's enough data.

### `errors.sql`: field diagnostics

Client errors + crashes from the 1.7.4+ reporting pipeline: snapshot, daily shape (version × screen × kind), top signatures by real occurrence count, the contract-drift alarm (decode / api_internal by version; a decode spike on one build means its wire shape disagrees with the server), crashes grouped by panic site (file:line), and a raw tail of the latest of each. Everything is anonymous and ages out at 90 days via the zervice upkeep prune.

### `swipe-memory.sql`: durable skips

Suppression totals with the skip/removal split, adoption among decks active in the last 30 days, per-deck depth distribution (flags anyone near the 5,000 cap), the 10 largest skip lists, and daily write volume.

### `zervice.sql`: the nightly job

What zervice's five steps do to the database. The card sync is the only step that records itself (one `zervice_metrics` row per run), so it gets the last 14 runs, a health line (hours since the last run, days without one, anything stuck in progress), weekly trends, night-over-night deltas and the cards that failed. The other steps record nothing, so their sections read what they leave behind: the catalog's size and printings per card, the newest sets, oracle tags and card profiles touched in the last day, each materialized view's size with a rough last-refresh proxy, and for the prunes whatever is past retention or due next. It ends with the list of steps that leave no record. Run it with `sudo -u postgres psql zwipe -f zcripts/metrics/zervice.sql`.

## Notes

- All timestamps are `TIMESTAMPTZ` and the pool is pinned to UTC, so every "day" / "last N days" window is UTC. Today's DAU is partial (the day isn't over yet).
- The activation funnel (overview section 3) is built from durable state (counters + decks), not the event log, so it's correct even for users who registered before event logging existed.
- Swipe directions: **right** = primary action (add on search / remove on deck view), **left** = skip/pass, **up** = maybeboard, **down** = undo.
- `anonymous_events` sessions are random per-launch UUIDs: one human can be many sessions, and a relaunch restarts the funnel. Read trends, not absolutes.
