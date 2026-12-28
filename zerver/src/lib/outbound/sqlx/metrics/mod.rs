//! Metrics repository implementation.

mod commanders_back;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::num::TryFromIntError;

use chrono::Utc;
use sqlx::{PgConnection, query};
use uuid::Uuid;
use zwipe_core::domain::auth::models::platform::ClientPlatform;
use zwipe_core::http::contracts::card::{HttpCardSwipes, HttpCommanderPicks};
use zwipe_core::http::contracts::metrics::{
    AnonymousEventKind, CardSignalDelta, CommanderSelectDelta, HttpCrashReport, HttpUsageBatch,
};

use crate::domain::metrics::models::card_stats::{CardStats, MVP_VESTING_DAYS};
use crate::domain::metrics::models::errors::MetricsError;
use crate::domain::metrics::models::kinds::{AdminAction, AuditAction, EventKind};
use crate::domain::metrics::models::lifetime_counters::LifetimeCounters;
use crate::domain::metrics::models::public_metrics::PublicMetrics;
use crate::domain::metrics::ports::MetricsRepository;
use crate::outbound::sqlx::metrics::commanders_back::{CommandersBack, SwipesBack, Undone};
use crate::outbound::sqlx::postgres::Postgres;

fn db(err: sqlx::Error) -> MetricsError {
    MetricsError::Database(err.into())
}

/// Adds `delta` to a running tally.
///
/// The clamped batch keeps tallies far inside `i64`; the error only fires if
/// that clamp is loosened.
fn add_tally(total: &mut i64, delta: i64) -> Result<(), MetricsError> {
    *total = total
        .checked_add(delta)
        .ok_or_else(|| MetricsError::Database(anyhow::anyhow!("a usage tally overflows i64")))?;
    Ok(())
}

/// One card's summed Add-stack counts across a flush, for `card_swipe_signal`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct CardTally {
    shown: i64,
    added: i64,
    skipped: i64,
    maybed: i64,
    removed: i64,
}

impl CardTally {
    /// Adds `signal`'s counts.
    fn add(&mut self, signal: &CardSignalDelta) -> Result<(), MetricsError> {
        add_tally(&mut self.shown, i64::from(signal.shown))?;
        add_tally(&mut self.added, i64::from(signal.added))?;
        add_tally(&mut self.skipped, i64::from(signal.skipped))?;
        add_tally(&mut self.maybed, i64::from(signal.maybed))?;
        add_tally(&mut self.removed, i64::from(signal.removed))
    }

    /// Adds `other`'s counts.
    fn sum(&mut self, other: &Self) -> Result<(), MetricsError> {
        add_tally(&mut self.shown, other.shown)?;
        add_tally(&mut self.added, other.added)?;
        add_tally(&mut self.skipped, other.skipped)?;
        add_tally(&mut self.maybed, other.maybed)?;
        add_tally(&mut self.removed, other.removed)
    }

    /// Each count lowered to at most `own`'s.
    fn capped(self, own: &Self) -> Self {
        Self {
            shown: self.shown.min(own.shown),
            added: self.added.min(own.added),
            skipped: self.skipped.min(own.skipped),
            maybed: self.maybed.min(own.maybed),
            removed: self.removed.min(own.removed),
        }
    }
}

/// One commander candidate's summed swipe select counts across a flush, for
/// `commander_select_signal`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct SelectTally {
    shown: i64,
    selected: i64,
    skipped: i64,
}

impl SelectTally {
    /// Adds `signal`'s counts.
    fn add(&mut self, signal: &CommanderSelectDelta) -> Result<(), MetricsError> {
        add_tally(&mut self.shown, i64::from(signal.shown))?;
        add_tally(&mut self.selected, i64::from(signal.selected))?;
        add_tally(&mut self.skipped, i64::from(signal.skipped))
    }
}

/// One count summed over a flush's commander signals.
fn commander_sum(
    signals: &[&CommanderSelectDelta],
    count: impl Fn(&CommanderSelectDelta) -> u32,
) -> i64 {
    signals.iter().map(|signal| i64::from(count(signal))).sum()
}

/// Whether a commander signal holds saves and no pick, pass or showing.
fn only_saves(signal: &CommanderSelectDelta) -> bool {
    signal.maybed > 0 && signal.shown == 0 && signal.selected == 0 && signal.skipped == 0
}

/// Converts a tally to the `INTEGER` a counter column holds.
///
/// [`HttpUsageBatch::clamped`] keeps every tally far inside `i32`, so this
/// only errors if that clamp is loosened past what the columns can take.
fn int_column<T>(tally: T) -> Result<i32, MetricsError>
where
    i32: TryFrom<T, Error = TryFromIntError>,
{
    i32::try_from(tally).map_err(|err| {
        MetricsError::Database(
            anyhow::Error::new(err).context("a usage tally overflows its INTEGER column"),
        )
    })
}

/// Reads a counter column, never negative, as the count the wire carries.
fn count(column: i64) -> Result<u64, MetricsError> {
    u64::try_from(column).map_err(|err| {
        MetricsError::Database(anyhow::Error::new(err).context("a counter column is negative"))
    })
}

/// `platform_daily_usage.platform` for a session with no platform.
const UNKNOWN_PLATFORM: &str = "unknown";

/// The `platform_daily_usage.platform` key: the platform's stored string, or
/// [`UNKNOWN_PLATFORM`].
fn platform_key(platform: Option<ClientPlatform>) -> &'static str {
    platform
        .as_ref()
        .map_or(UNKNOWN_PLATFORM, ClientPlatform::as_str)
}

/// Impressions one user may feed the pooled signals per UTC day. A heavy
/// session is a few hundred decisions; this is well above that and far
/// below what it takes to move a commander's ranking alone.
pub const DAILY_SIGNAL_SHOWN_CAP: i64 = 5_000;

/// Every oracle id a flush's signals name, those it takes back included:
/// swiped cards and commander candidates alike.
fn signals_wanted(batch: &HttpUsageBatch) -> Vec<Uuid> {
    let back = &batch.taken_back;
    batch
        .signals
        .iter()
        .chain(&back.signals)
        .map(|s| s.card_oracle_id)
        .chain(
            batch
                .select_signals
                .iter()
                .chain(&back.select_signals)
                .map(|s| s.commander_oracle_id),
        )
        .collect()
}

/// Accumulated gesture counts for one `(context, otag)` pair within a flush.
#[derive(Default)]
struct OtagTally {
    shown: i64,
    added: i64,
    skipped: i64,
    maybed: i64,
    removed: i64,
}

/// Canonical color-identity key for the generalized `(format, CI)` context:
/// WUBRG-ordered single-letter codes, colorless collapses to `C` (matching the
/// weekly facet-signal convention). Stable regardless of the stored color order.
fn canonical_color_identity(colors: &[String]) -> String {
    let mut key = String::new();
    for c in ["W", "U", "B", "R", "G"] {
        if colors.iter().any(|x| x.as_str() == c) {
            key.push_str(c);
        }
    }
    if key.is_empty() { "C".to_string() } else { key }
}

/// Each deck named in `signals` that `user_id` owns, mapped to its
/// commander's oracle id (EDH) and its `format_ci:<format>:<CI>` key. The
/// client sends only the deck and the server derives the rest, so a client can
/// only attribute signal to decks it owns.
async fn deck_contexts(
    conn: &mut PgConnection,
    user_id: Uuid,
    signals: impl Iterator<Item = &CardSignalDelta>,
) -> Result<HashMap<Uuid, (Option<Uuid>, Option<String>)>, MetricsError> {
    let deck_ids: Vec<Uuid> = {
        let mut ids: Vec<Uuid> = signals.filter_map(|s| s.deck_id).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    };
    // deck_id -> (commander_oracle_id, format_ci key).
    let mut deck_ctx: HashMap<Uuid, (Option<Uuid>, Option<String>)> = HashMap::new();
    if !deck_ids.is_empty() {
        let rows = query!(
            r#"SELECT d.id, d.format,
                          (SELECT sd.oracle_id FROM scryfall_data sd WHERE sd.id = d.commander_id)
                              AS commander_oracle_id,
                          (SELECT array_agg(DISTINCT ci)
                             FROM scryfall_data sci, unnest(sci.color_identity) AS ci
                            WHERE sci.id = ANY(ARRAY[d.commander_id, d.partner_commander_id, d.background_id, d.signature_spell_id]
                                               || ARRAY(SELECT dc.scryfall_data_id FROM deck_cards dc
                                                        WHERE dc.deck_id = d.id AND dc.board = 'deck'))) AS color_identity
                   FROM decks d
                   WHERE d.id = ANY($1) AND d.user_id = $2"#,
            &deck_ids[..],
            user_id,
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(db)?;
        for row in rows {
            let format_ci = row.format.map(|format| {
                let ci = canonical_color_identity(row.color_identity.as_deref().unwrap_or(&[]));
                format!("format_ci:{format}:{ci}")
            });
            deck_ctx.insert(row.id, (row.commander_oracle_id, format_ci));
        }
    }
    Ok(deck_ctx)
}

use crate::outbound::sqlx::deck::MAX_SUPPRESSIONS_PER_DECK;

impl MetricsRepository for Postgres {
    #[expect(
        clippy::too_many_lines,
        reason = "one usage flush in one transaction, each counter table written in turn"
    )]
    async fn apply_usage(
        &self,
        user_id: Uuid,
        platform: Option<ClientPlatform>,
        batch: &HttpUsageBatch,
    ) -> Result<(), MetricsError> {
        // Clamp untrusted counts before they touch any counter: stops a client
        // inflating lifetime / marketing totals, and bounds the i32 casts for
        // the weekly INTEGER columns. Lifetime and daily counters are BIGINT.
        let batch = batch.clamped();

        let right = i64::from(batch.swipes_right);
        let left = i64::from(batch.swipes_left);
        let up = i64::from(batch.swipes_up);
        let down = i64::from(batch.swipes_down);
        let searches = i64::from(batch.searches);

        let mut tx = self.pool.begin().await.map_err(db)?;

        query!(
            r#"UPDATE user_lifetime_counters
               SET swipes_right = swipes_right + $2,
                   swipes_left  = swipes_left  + $3,
                   swipes_up    = swipes_up    + $4,
                   swipes_down  = swipes_down  + $5,
                   searches     = searches     + $6,
                   updated_at   = NOW()
               WHERE user_id = $1"#,
            user_id,
            right,
            left,
            up,
            down,
            searches,
        )
        .execute(&mut *tx)
        .await
        .map_err(db)?;

        query!(
            r#"INSERT INTO user_daily_activity
                   (user_id, day, swipes_right, swipes_left, swipes_up, swipes_down, searches)
               VALUES ($1, (NOW() AT TIME ZONE 'UTC')::date, $2, $3, $4, $5, $6)
               ON CONFLICT (user_id, day) DO UPDATE SET
                   swipes_right = user_daily_activity.swipes_right + EXCLUDED.swipes_right,
                   swipes_left  = user_daily_activity.swipes_left  + EXCLUDED.swipes_left,
                   swipes_up    = user_daily_activity.swipes_up    + EXCLUDED.swipes_up,
                   swipes_down  = user_daily_activity.swipes_down  + EXCLUDED.swipes_down,
                   searches     = user_daily_activity.searches     + EXCLUDED.searches"#,
            user_id,
            right,
            left,
            up,
            down,
            searches,
        )
        .execute(&mut *tx)
        .await
        .map_err(db)?;

        // What the batch takes back: swipes an undo reversed after their flush.
        // Every subtraction stops at zero and none makes a row. A day's or a
        // week's count gives up what it holds newest bucket first, back to the
        // one before, so an undo just past midnight or into a new week finds
        // the swipe in the bucket it counted in.
        let taking_back = !batch.taken_back.is_empty();
        let back_right = i64::from(batch.taken_back.swipes_right);
        let back_left = i64::from(batch.taken_back.swipes_left);
        let back_up = i64::from(batch.taken_back.swipes_up);
        if taking_back {
            query!(
                r#"UPDATE user_lifetime_counters
                   SET swipes_right = GREATEST(swipes_right - $2, 0),
                       swipes_left  = GREATEST(swipes_left  - $3, 0),
                       swipes_up    = GREATEST(swipes_up    - $4, 0),
                       updated_at   = NOW()
                   WHERE user_id = $1"#,
                user_id,
                back_right,
                back_left,
                back_up,
            )
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }

        let r32 = int_column(batch.swipes_right)?;
        let l32 = int_column(batch.swipes_left)?;
        let u32 = int_column(batch.swipes_up)?;
        let d32 = int_column(batch.swipes_down)?;
        let s32 = int_column(batch.searches)?;

        // Each owned deck's commander (EDH) and `format_ci` key (non-EDH), for
        // the three signal sinks below.
        let back = &batch.taken_back;
        let deck_ctx =
            deck_contexts(&mut tx, user_id, batch.signals.iter().chain(&back.signals)).await?;

        // Only cards the catalog knows feed the pooled signals: an unknown id
        // is a client inventing data, and a dead row otherwise.
        let known: HashSet<Uuid> = {
            let mut wanted: Vec<Uuid> = signals_wanted(&batch);
            wanted.sort_unstable();
            wanted.dedup();
            if wanted.is_empty() {
                HashSet::new()
            } else {
                query!(
                    "SELECT oracle_id FROM latest_cards WHERE oracle_id = ANY($1)",
                    &wanted[..],
                )
                .fetch_all(&mut *tx)
                .await
                .map_err(db)?
                .into_iter()
                .filter_map(|row| row.oracle_id)
                .collect()
            }
        };
        let mut signals: Vec<&CardSignalDelta> = batch
            .signals
            .iter()
            .filter(|s| known.contains(&s.card_oracle_id))
            .collect();
        let mut select_signals: Vec<&CommanderSelectDelta> = batch
            .select_signals
            .iter()
            .filter(|s| known.contains(&s.commander_oracle_id))
            .collect();
        let back_signals: Vec<&CardSignalDelta> = back
            .signals
            .iter()
            .filter(|s| known.contains(&s.card_oracle_id))
            .collect();
        // Swipe select has no per-user row to bound a take-back by, so its
        // take-backs spend the daily budget below as its picks do.
        let mut back_select: Vec<&CommanderSelectDelta> = back
            .select_signals
            .iter()
            .filter(|s| known.contains(&s.commander_oracle_id))
            .collect();
        let commander_of = |sig: &CardSignalDelta| {
            sig.deck_id
                .and_then(|id| deck_ctx.get(&id))
                .and_then(|c| c.0)
        };

        // A day's worth of impressions per user. Past the cap the flush is
        // still accepted, but none of its signals reach the pooled tables, so
        // one account cannot steer what every other user of a commander sees.
        let mut shown_total: i64 = signals.iter().map(|s| i64::from(s.shown)).sum();
        add_tally(
            &mut shown_total,
            select_signals
                .iter()
                .chain(&back_select)
                .map(|s| i64::from(s.shown))
                .sum(),
        )?;
        if shown_total > 0 {
            let today_total = sqlx::query_scalar!(
                r#"INSERT INTO usage_signal_budget (user_id, day, shown)
                   VALUES ($1, (NOW() AT TIME ZONE 'UTC')::date, $2)
                   ON CONFLICT (user_id, day) DO UPDATE SET
                       shown = usage_signal_budget.shown + EXCLUDED.shown
                   RETURNING shown"#,
                user_id,
                shown_total,
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(db)?;
            query!(
                "DELETE FROM usage_signal_budget WHERE day < (NOW() AT TIME ZONE 'UTC')::date - 2"
            )
            .execute(&mut *tx)
            .await
            .map_err(db)?;
            if today_total > DAILY_SIGNAL_SHOWN_CAP {
                tracing::warn!(
                    event = "signal_budget_exceeded",
                    user_id = %user_id,
                    today_total,
                    "usage flush over the daily signal budget; its signals are dropped"
                );
                signals.clear();
                select_signals.clear();
                back_select.clear();
            }
        }

        // The pooled per-(commander, card) and per-card rows, which every user's
        // flushes share. The flush's swipes raise them, summed per row. What it
        // takes back lowers them by no more than this user's own row holds, so a
        // take-back never lowers what other users' swipes put there; a deck with
        // no commander has no such row, so its take-backs lower only this user's
        // own counts. Each table is written in one pass in key order, raise then
        // lower per row, so two overlapping flushes queue on the first shared row
        // instead of deadlocking.
        let mut raise: BTreeMap<(Uuid, Uuid), CardTally> = BTreeMap::new();
        for sig in &signals {
            if let Some(commander) = commander_of(sig) {
                raise
                    .entry((commander, sig.card_oracle_id))
                    .or_default()
                    .add(sig)?;
            }
        }
        let mut lower: BTreeMap<(Uuid, Uuid), CardTally> = BTreeMap::new();
        for sig in &back_signals {
            if let Some(commander) = commander_of(sig) {
                lower
                    .entry((commander, sig.card_oracle_id))
                    .or_default()
                    .add(sig)?;
            }
        }
        if !lower.is_empty() {
            let (commanders, cards): (Vec<Uuid>, Vec<Uuid>) = lower.keys().copied().unzip();
            let own: HashMap<(Uuid, Uuid), CardTally> = query!(
                r#"SELECT commander_oracle_id, card_oracle_id, shown, added, skipped, maybed, removed
                   FROM user_card_signal
                   WHERE user_id = $1
                     AND (commander_oracle_id, card_oracle_id) IN
                         (SELECT * FROM UNNEST($2::uuid[], $3::uuid[]))"#,
                user_id,
                &commanders[..],
                &cards[..],
            )
            .fetch_all(&mut *tx)
            .await
            .map_err(db)?
            .into_iter()
            .map(|row| {
                let tally = CardTally {
                    shown: row.shown,
                    added: row.added,
                    skipped: row.skipped,
                    maybed: row.maybed,
                    removed: row.removed,
                };
                ((row.commander_oracle_id, row.card_oracle_id), tally)
            })
            .collect();
            lower = lower
                .into_iter()
                .filter_map(|(key, tally)| {
                    let capped = tally.capped(&own.get(&key).copied().unwrap_or_default());
                    (capped != CardTally::default()).then_some((key, capped))
                })
                .collect();
        }
        let led: BTreeSet<(Uuid, Uuid)> = raise.keys().chain(lower.keys()).copied().collect();

        // First-party suggestion signal, per (commander, card) with the commander
        // resolved from the deck. Pure aggregate, no user_id. A deck with no
        // commander feeds the otag-context signal below via (format, CI) instead.
        for key @ (commander, card) in &led {
            if let Some(t) = raise.get(key) {
                query!(
                    r#"INSERT INTO commander_card_signal
                       (commander_oracle_id, card_oracle_id, shown, added, skipped, maybed, removed, updated_at)
                   VALUES ($1, $2, $3, $4, $5, $6, $7, NOW())
                   ON CONFLICT (commander_oracle_id, card_oracle_id) DO UPDATE SET
                       shown      = commander_card_signal.shown    + EXCLUDED.shown,
                       added      = commander_card_signal.added    + EXCLUDED.added,
                       skipped    = commander_card_signal.skipped  + EXCLUDED.skipped,
                       maybed     = commander_card_signal.maybed   + EXCLUDED.maybed,
                       removed    = commander_card_signal.removed  + EXCLUDED.removed,
                       updated_at = NOW()"#,
                    commander,
                    card,
                    t.shown,
                    t.added,
                    t.skipped,
                    t.maybed,
                    t.removed,
                )
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            }
            if let Some(t) = lower.get(key) {
                query!(
                    r#"UPDATE commander_card_signal
                       SET shown      = GREATEST(shown   - $3, 0),
                           added      = GREATEST(added   - $4, 0),
                           skipped    = GREATEST(skipped - $5, 0),
                           maybed     = GREATEST(maybed  - $6, 0),
                           removed    = GREATEST(removed - $7, 0),
                           updated_at = NOW()
                       WHERE commander_oracle_id = $1 AND card_oracle_id = $2"#,
                    commander,
                    card,
                    t.shown,
                    t.added,
                    t.skipped,
                    t.maybed,
                    t.removed,
                )
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            }
        }

        // Per-user mirror of the aggregate signal: same deltas, user-keyed.
        // Feeds future personalization and bounds this user's take-backs.
        for key @ (commander, card) in &led {
            if let Some(t) = raise.get(key) {
                query!(
                    r#"INSERT INTO user_card_signal
                       (user_id, commander_oracle_id, card_oracle_id, shown, added, skipped, maybed, removed, updated_at)
                   VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NOW())
                   ON CONFLICT (user_id, commander_oracle_id, card_oracle_id) DO UPDATE SET
                       shown      = user_card_signal.shown    + EXCLUDED.shown,
                       added      = user_card_signal.added    + EXCLUDED.added,
                       skipped    = user_card_signal.skipped  + EXCLUDED.skipped,
                       maybed     = user_card_signal.maybed   + EXCLUDED.maybed,
                       removed    = user_card_signal.removed  + EXCLUDED.removed,
                       updated_at = NOW()"#,
                    user_id,
                    commander,
                    card,
                    t.shown,
                    t.added,
                    t.skipped,
                    t.maybed,
                    t.removed,
                )
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            }
            if let Some(t) = lower.get(key) {
                query!(
                    r#"UPDATE user_card_signal
                       SET shown      = GREATEST(shown   - $4, 0),
                           added      = GREATEST(added   - $5, 0),
                           skipped    = GREATEST(skipped - $6, 0),
                           maybed     = GREATEST(maybed  - $7, 0),
                           removed    = GREATEST(removed - $8, 0),
                           updated_at = NOW()
                       WHERE user_id = $1 AND commander_oracle_id = $2 AND card_oracle_id = $3"#,
                    user_id,
                    commander,
                    card,
                    t.shown,
                    t.added,
                    t.skipped,
                    t.maybed,
                    t.removed,
                )
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            }
        }

        // Every-format per-card signal: the same deltas from every deck the user
        // owns, with or without a commander, summed per card. Pure aggregate, no
        // user_id. Take-backs lower it by the bounded per-commander amounts.
        let mut per_card: BTreeMap<Uuid, CardTally> = BTreeMap::new();
        for sig in signals
            .iter()
            .filter(|s| s.deck_id.is_some_and(|id| deck_ctx.contains_key(&id)))
        {
            per_card.entry(sig.card_oracle_id).or_default().add(sig)?;
        }
        let mut per_card_back: BTreeMap<Uuid, CardTally> = BTreeMap::new();
        for ((_, card), tally) in &lower {
            per_card_back.entry(*card).or_default().sum(tally)?;
        }
        let cards: BTreeSet<Uuid> = per_card
            .keys()
            .chain(per_card_back.keys())
            .copied()
            .collect();
        for card in &cards {
            if let Some(tally) = per_card.get(card) {
                query!(
                    r#"INSERT INTO card_swipe_signal
                       (card_oracle_id, shown, added, skipped, maybed, removed, updated_at)
                   VALUES ($1, $2, $3, $4, $5, $6, NOW())
                   ON CONFLICT (card_oracle_id) DO UPDATE SET
                       shown      = card_swipe_signal.shown    + EXCLUDED.shown,
                       added      = card_swipe_signal.added    + EXCLUDED.added,
                       skipped    = card_swipe_signal.skipped  + EXCLUDED.skipped,
                       maybed     = card_swipe_signal.maybed   + EXCLUDED.maybed,
                       removed    = card_swipe_signal.removed  + EXCLUDED.removed,
                       updated_at = NOW()"#,
                    card,
                    tally.shown,
                    tally.added,
                    tally.skipped,
                    tally.maybed,
                    tally.removed,
                )
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            }
            if let Some(tally) = per_card_back.get(card) {
                query!(
                    r#"UPDATE card_swipe_signal
                       SET shown      = GREATEST(shown   - $2, 0),
                           added      = GREATEST(added   - $3, 0),
                           skipped    = GREATEST(skipped - $4, 0),
                           maybed     = GREATEST(maybed  - $5, 0),
                           removed    = GREATEST(removed - $6, 0),
                           updated_at = NOW()
                       WHERE card_oracle_id = $1"#,
                    card,
                    tally.shown,
                    tally.added,
                    tally.skipped,
                    tally.maybed,
                    tally.removed,
                )
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            }
        }

        // Generalized-context per-otag signal (the cross-format dataset). For every add-stack
        // signal we credit each OTAG OF THE SWIPED CARD (card_profiles.oracle_tags),
        // keyed by the deck's generalized context:
        //   * commander present → 'commander:<oracle_id>',
        //   * else deck_id present → 'format_ci:<format>:<CI>' from the deck row
        //     (non-Commander decks; ownership-scoped). Nothing otag/format/CI is on
        //     the wire; it is all derived here. Pure aggregate, no user_id.
        if !signals.is_empty() {
            // Otags of every swiped card (cards with none contribute nothing).
            let signal_card_ids: Vec<Uuid> = signals.iter().map(|s| s.card_oracle_id).collect();
            let otag_rows = query!(
                r#"SELECT lc.oracle_id, cp.oracle_tags
                   FROM latest_cards lc
                   JOIN card_profiles cp ON cp.scryfall_data_id = lc.id
                   WHERE lc.oracle_id = ANY($1)"#,
                &signal_card_ids[..],
            )
            .fetch_all(&mut *tx)
            .await
            .map_err(db)?;

            let mut card_otags: HashMap<Uuid, Vec<String>> = HashMap::new();
            for row in otag_rows {
                let Some(oracle_id) = row.oracle_id else {
                    continue;
                };
                let tags: Vec<String> = row.oracle_tags.as_array().map_or_default(|a| {
                    a.iter()
                        .filter_map(|t| t.as_str().map(str::to_string))
                        .collect()
                });
                if !tags.is_empty() {
                    card_otags.insert(oracle_id, tags);
                }
            }

            // Aggregate gesture counts per (context_key, otag), then upsert once each.
            // Context comes from the deck resolved above: a Commander deck keys on
            // `commander:<oracle_id>`, a non-Commander deck on `format_ci:<format>:<CI>`.
            let mut otag_tallies: BTreeMap<(String, String), OtagTally> = BTreeMap::new();
            for sig in &signals {
                let deck_c = sig.deck_id.and_then(|id| deck_ctx.get(&id));
                let commander = deck_c.and_then(|c| c.0);
                let context_key = if let Some(commander) = commander {
                    format!("commander:{commander}")
                } else if let Some(key) = deck_c.and_then(|c| c.1.as_ref()) {
                    key.clone()
                } else {
                    continue;
                };
                let Some(otags) = card_otags.get(&sig.card_oracle_id) else {
                    continue;
                };
                for otag in otags {
                    let t = otag_tallies
                        .entry((context_key.clone(), otag.clone()))
                        .or_default();
                    add_tally(&mut t.shown, i64::from(sig.shown))?;
                    add_tally(&mut t.added, i64::from(sig.added))?;
                    add_tally(&mut t.skipped, i64::from(sig.skipped))?;
                    add_tally(&mut t.maybed, i64::from(sig.maybed))?;
                    add_tally(&mut t.removed, i64::from(sig.removed))?;
                }
            }

            for ((context_key, oracle_tag), t) in &otag_tallies {
                query!(
                    r#"INSERT INTO otag_context_signal
                           (context_key, oracle_tag, shown, added, skipped, maybed, removed, updated_at)
                       VALUES ($1, $2, $3, $4, $5, $6, $7, NOW())
                       ON CONFLICT (context_key, oracle_tag) DO UPDATE SET
                           shown      = otag_context_signal.shown   + EXCLUDED.shown,
                           added      = otag_context_signal.added   + EXCLUDED.added,
                           skipped    = otag_context_signal.skipped + EXCLUDED.skipped,
                           maybed     = otag_context_signal.maybed  + EXCLUDED.maybed,
                           removed    = otag_context_signal.removed + EXCLUDED.removed,
                           updated_at = NOW()"#,
                    context_key,
                    oracle_tag,
                    t.shown,
                    t.added,
                    t.skipped,
                    t.maybed,
                    t.removed,
                )
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            }
        }

        // Commander-select signal: pooled shown/selected/skipped per candidate,
        // raised by the flush's picks and lowered by its budgeted take-backs, in
        // one pass in key order. Pure aggregate: no user_id and no per-user
        // mirror, since the commander ordering reads only the pooled counts. A
        // save is no pick or pass, so a signal of saves alone never reaches it.
        let mut picks: BTreeMap<Uuid, SelectTally> = BTreeMap::new();
        for sig in select_signals.iter().filter(|s| !only_saves(s)) {
            picks.entry(sig.commander_oracle_id).or_default().add(sig)?;
        }
        let mut picks_back: BTreeMap<Uuid, SelectTally> = BTreeMap::new();
        for sig in back_select.iter().filter(|s| !only_saves(s)) {
            picks_back
                .entry(sig.commander_oracle_id)
                .or_default()
                .add(sig)?;
        }
        let candidates: BTreeSet<Uuid> = picks.keys().chain(picks_back.keys()).copied().collect();
        for candidate in &candidates {
            if let Some(t) = picks.get(candidate) {
                query!(
                    r#"INSERT INTO commander_select_signal
                       (commander_oracle_id, shown, selected, skipped, updated_at)
                   VALUES ($1, $2, $3, $4, NOW())
                   ON CONFLICT (commander_oracle_id) DO UPDATE SET
                       shown      = commander_select_signal.shown    + EXCLUDED.shown,
                       selected   = commander_select_signal.selected + EXCLUDED.selected,
                       skipped    = commander_select_signal.skipped  + EXCLUDED.skipped,
                       updated_at = NOW()"#,
                    candidate,
                    t.shown,
                    t.selected,
                    t.skipped,
                )
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            }
            if let Some(t) = picks_back.get(candidate) {
                query!(
                    r#"UPDATE commander_select_signal
                       SET shown      = GREATEST(shown    - $2, 0),
                           selected   = GREATEST(selected - $3, 0),
                           skipped    = GREATEST(skipped  - $4, 0),
                           updated_at = NOW()
                       WHERE commander_oracle_id = $1"#,
                    candidate,
                    t.shown,
                    t.selected,
                    t.skipped,
                )
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            }
        }

        // Weekly scalar counters (ISO week, Monday UTC). Clamped inputs keep
        // the per-flush sums (≤1,000 signals × ≤200 each) well inside i32.
        // A commander picked counts as added, one passed as skipped and one saved
        // as maybed, so the outcomes cover the same swipes the directions do.
        let mut added_sum: i64 = signals.iter().map(|s| i64::from(s.added)).sum();
        let mut skipped_sum: i64 = signals.iter().map(|s| i64::from(s.skipped)).sum();
        let mut maybed_sum: i64 = signals.iter().map(|s| i64::from(s.maybed)).sum();
        add_tally(
            &mut added_sum,
            commander_sum(&select_signals, |s| s.selected),
        )?;
        add_tally(
            &mut skipped_sum,
            commander_sum(&select_signals, |s| s.skipped),
        )?;
        add_tally(
            &mut maybed_sum,
            commander_sum(&select_signals, |s| s.maybed),
        )?;
        let removed_sum: i64 = signals.iter().map(|s| i64::from(s.removed)).sum();
        query!(
            r#"INSERT INTO user_week_signal
                   (user_id, week_start, swipes_right, swipes_left, swipes_up, swipes_down, searches, added, skipped, maybed, removed)
               VALUES ($1, (date_trunc('week', now() AT TIME ZONE 'utc'))::date, $2, $3, $4, $5, $6, $7, $8, $9, $10)
               ON CONFLICT (user_id, week_start) DO UPDATE SET
                   swipes_right = user_week_signal.swipes_right + EXCLUDED.swipes_right,
                   swipes_left  = user_week_signal.swipes_left  + EXCLUDED.swipes_left,
                   swipes_up    = user_week_signal.swipes_up    + EXCLUDED.swipes_up,
                   swipes_down  = user_week_signal.swipes_down  + EXCLUDED.swipes_down,
                   searches     = user_week_signal.searches     + EXCLUDED.searches,
                   added        = user_week_signal.added        + EXCLUDED.added,
                   skipped      = user_week_signal.skipped      + EXCLUDED.skipped,
                   maybed       = user_week_signal.maybed       + EXCLUDED.maybed,
                   removed      = user_week_signal.removed      + EXCLUDED.removed"#,
            user_id,
            r32,
            l32,
            u32,
            d32,
            s32,
            int_column(added_sum)?,
            int_column(skipped_sum)?,
            int_column(maybed_sum)?,
            int_column(removed_sum)?,
        )
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        // The day's outcomes, beside its swipe directions: the same sums the
        // week takes, on the row this flush's daily upsert wrote above.
        if [added_sum, skipped_sum, maybed_sum, removed_sum]
            .iter()
            .any(|&sum| sum > 0)
        {
            query!(
                r#"UPDATE user_daily_activity
                   SET added   = added   + $2,
                       skipped = skipped + $3,
                       maybed  = maybed  + $4,
                       removed = removed + $5
                   WHERE user_id = $1 AND day = (NOW() AT TIME ZONE 'UTC')::date"#,
                user_id,
                added_sum,
                skipped_sum,
                maybed_sum,
                removed_sum,
            )
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }
        // The same flush by the quarter hour, for days read in the viewer's own zone.
        if [
            right,
            left,
            up,
            down,
            searches,
            added_sum,
            skipped_sum,
            maybed_sum,
            removed_sum,
        ]
        .iter()
        .any(|&n| n > 0)
        {
            query!(
                r#"INSERT INTO user_activity_buckets
                       (user_id, bucket, swipes_right, swipes_left, swipes_up, swipes_down,
                        searches, added, skipped, maybed, removed)
                   VALUES ($1, date_bin('15 minutes', now(), TIMESTAMPTZ '2000-01-01 00:00:00+00'),
                           $2, $3, $4, $5, $6, $7, $8, $9, $10)
                   ON CONFLICT (user_id, bucket) DO UPDATE SET
                       swipes_right = user_activity_buckets.swipes_right + EXCLUDED.swipes_right,
                       swipes_left  = user_activity_buckets.swipes_left  + EXCLUDED.swipes_left,
                       swipes_up    = user_activity_buckets.swipes_up    + EXCLUDED.swipes_up,
                       swipes_down  = user_activity_buckets.swipes_down  + EXCLUDED.swipes_down,
                       searches     = user_activity_buckets.searches     + EXCLUDED.searches,
                       added        = user_activity_buckets.added        + EXCLUDED.added,
                       skipped      = user_activity_buckets.skipped      + EXCLUDED.skipped,
                       maybed       = user_activity_buckets.maybed       + EXCLUDED.maybed,
                       removed      = user_activity_buckets.removed      + EXCLUDED.removed"#,
                user_id,
                right,
                left,
                up,
                down,
                searches,
                added_sum,
                skipped_sum,
                maybed_sum,
                removed_sum,
            )
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }
        if taking_back {
            let mut week = CardTally::default();
            for sig in &back_signals {
                week.add(sig)?;
            }
            // Read before the subtractions below, which it must agree with.
            let commanders_back = CommandersBack::plan(
                &mut tx,
                user_id,
                &SwipesBack {
                    right: Undone {
                        swipes: back_right,
                        cards: week.added,
                        commanders: commander_sum(&back_select, |s| s.selected),
                    },
                    left: Undone {
                        swipes: back_left,
                        cards: week.skipped,
                        commanders: commander_sum(&back_select, |s| s.skipped),
                    },
                    up: Undone {
                        swipes: back_up,
                        cards: week.maybed,
                        commanders: commander_sum(&back_select, |s| s.maybed),
                    },
                },
            )
            .await
            .map_err(db)?;
            query!(
                r#"WITH newer AS (
                       SELECT day,
                              COALESCE(SUM(swipes_right) OVER w, 0) AS right_newer,
                              COALESCE(SUM(swipes_left)  OVER w, 0) AS left_newer,
                              COALESCE(SUM(swipes_up)    OVER w, 0) AS up_newer
                       FROM user_daily_activity
                       WHERE user_id = $1 AND day >= (NOW() AT TIME ZONE 'UTC')::date - 1
                       WINDOW w AS (ORDER BY day DESC ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING)
                   )
                   UPDATE user_daily_activity a
                   SET swipes_right = a.swipes_right - LEAST(a.swipes_right, GREATEST($2::int8 - n.right_newer, 0)),
                       swipes_left  = a.swipes_left  - LEAST(a.swipes_left,  GREATEST($3::int8 - n.left_newer,  0)),
                       swipes_up    = a.swipes_up    - LEAST(a.swipes_up,    GREATEST($4::int8 - n.up_newer,    0))
                   FROM newer n
                   WHERE a.user_id = $1 AND a.day = n.day"#,
                user_id,
                back_right,
                back_left,
                back_up,
            )
            .execute(&mut *tx)
            .await
            .map_err(db)?;
            query!(
                r#"WITH newer AS (
                       SELECT week_start,
                              COALESCE(SUM(swipes_right) OVER w, 0) AS right_newer,
                              COALESCE(SUM(swipes_left)  OVER w, 0) AS left_newer,
                              COALESCE(SUM(swipes_up)    OVER w, 0) AS up_newer,
                              COALESCE(SUM(added)        OVER w, 0) AS added_newer,
                              COALESCE(SUM(skipped)      OVER w, 0) AS skipped_newer,
                              COALESCE(SUM(maybed)       OVER w, 0) AS maybed_newer,
                              COALESCE(SUM(removed)      OVER w, 0) AS removed_newer
                       FROM user_week_signal
                       WHERE user_id = $1
                         AND week_start >= (date_trunc('week', now() AT TIME ZONE 'utc'))::date - 7
                       WINDOW w AS (ORDER BY week_start DESC ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING)
                   )
                   UPDATE user_week_signal s
                   SET swipes_right = s.swipes_right - LEAST(s.swipes_right, GREATEST($2::int8 - n.right_newer,   0)),
                       swipes_left  = s.swipes_left  - LEAST(s.swipes_left,  GREATEST($3::int8 - n.left_newer,    0)),
                       swipes_up    = s.swipes_up    - LEAST(s.swipes_up,    GREATEST($4::int8 - n.up_newer,      0)),
                       added        = s.added        - LEAST(s.added,        GREATEST($5::int8 - n.added_newer,   0)),
                       skipped      = s.skipped      - LEAST(s.skipped,      GREATEST($6::int8 - n.skipped_newer, 0)),
                       maybed       = s.maybed       - LEAST(s.maybed,       GREATEST($7::int8 - n.maybed_newer,  0)),
                       removed      = s.removed      - LEAST(s.removed,      GREATEST($8::int8 - n.removed_newer, 0))
                   FROM newer n
                   WHERE s.user_id = $1 AND s.week_start = n.week_start"#,
                user_id,
                back_right,
                back_left,
                back_up,
                week.added,
                week.skipped,
                week.maybed,
                week.removed,
            )
            .execute(&mut *tx)
            .await
            .map_err(db)?;
            query!(
                r#"WITH newer AS (
                       SELECT day,
                              COALESCE(SUM(added)   OVER w, 0) AS added_newer,
                              COALESCE(SUM(skipped) OVER w, 0) AS skipped_newer,
                              COALESCE(SUM(maybed)  OVER w, 0) AS maybed_newer,
                              COALESCE(SUM(removed) OVER w, 0) AS removed_newer
                       FROM user_daily_activity
                       WHERE user_id = $1 AND day >= (NOW() AT TIME ZONE 'UTC')::date - 1
                       WINDOW w AS (ORDER BY day DESC ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING)
                   )
                   UPDATE user_daily_activity a
                   SET added   = a.added   - LEAST(a.added,   GREATEST($2::int8 - n.added_newer,   0)),
                       skipped = a.skipped - LEAST(a.skipped, GREATEST($3::int8 - n.skipped_newer, 0)),
                       maybed  = a.maybed  - LEAST(a.maybed,  GREATEST($4::int8 - n.maybed_newer,  0)),
                       removed = a.removed - LEAST(a.removed, GREATEST($5::int8 - n.removed_newer, 0))
                   FROM newer n
                   WHERE a.user_id = $1 AND a.day = n.day"#,
                user_id,
                week.added,
                week.skipped,
                week.maybed,
                week.removed,
            )
            .execute(&mut *tx)
            .await
            .map_err(db)?;
            // The buckets give up the same span as the days, newest first.
            query!(
                r#"WITH newer AS (
                       SELECT bucket,
                              COALESCE(SUM(swipes_right) OVER w, 0) AS right_newer,
                              COALESCE(SUM(swipes_left)  OVER w, 0) AS left_newer,
                              COALESCE(SUM(swipes_up)    OVER w, 0) AS up_newer,
                              COALESCE(SUM(added)        OVER w, 0) AS added_newer,
                              COALESCE(SUM(skipped)      OVER w, 0) AS skipped_newer,
                              COALESCE(SUM(maybed)       OVER w, 0) AS maybed_newer,
                              COALESCE(SUM(removed)      OVER w, 0) AS removed_newer
                       FROM user_activity_buckets
                       WHERE user_id = $1
                         AND bucket >= ((now() AT TIME ZONE 'UTC')::date - 1)::timestamp AT TIME ZONE 'UTC'
                       WINDOW w AS (ORDER BY bucket DESC ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING)
                   )
                   UPDATE user_activity_buckets b
                   SET swipes_right = b.swipes_right - LEAST(b.swipes_right, GREATEST($2::int8 - n.right_newer,   0)),
                       swipes_left  = b.swipes_left  - LEAST(b.swipes_left,  GREATEST($3::int8 - n.left_newer,    0)),
                       swipes_up    = b.swipes_up    - LEAST(b.swipes_up,    GREATEST($4::int8 - n.up_newer,      0)),
                       added        = b.added        - LEAST(b.added,        GREATEST($5::int8 - n.added_newer,   0)),
                       skipped      = b.skipped      - LEAST(b.skipped,      GREATEST($6::int8 - n.skipped_newer, 0)),
                       maybed       = b.maybed       - LEAST(b.maybed,       GREATEST($7::int8 - n.maybed_newer,  0)),
                       removed      = b.removed      - LEAST(b.removed,      GREATEST($8::int8 - n.removed_newer, 0))
                   FROM newer n
                   WHERE b.user_id = $1 AND b.bucket = n.bucket"#,
                user_id,
                back_right,
                back_left,
                back_up,
                week.added,
                week.skipped,
                week.maybed,
                week.removed,
            )
            .execute(&mut *tx)
            .await
            .map_err(db)?;
            if let Some(back) = commanders_back {
                back.take(&mut tx, user_id).await.map_err(db)?;
            }
        }

        // Weekly facet counters: what kinds of cards this user accepted, by
        // mechanical category and color identity (colorless → 'C').
        let added_oracle_ids: Vec<Uuid> = batch
            .signals
            .iter()
            .filter(|s| s.added > 0)
            .map(|s| s.card_oracle_id)
            .collect();
        if !added_oracle_ids.is_empty() {
            let rows = query!(
                r#"SELECT lc.oracle_id, lc.color_identity, cp.card_roles
                   FROM latest_cards lc
                   JOIN card_profiles cp ON cp.scryfall_data_id = lc.id
                   WHERE lc.oracle_id = ANY($1)"#,
                &added_oracle_ids[..],
            )
            .fetch_all(&mut *tx)
            .await
            .map_err(db)?;

            let mut card_facets: HashMap<Uuid, (Vec<String>, Vec<String>)> = HashMap::new();
            for row in rows {
                let Some(oracle_id) = row.oracle_id else {
                    continue;
                };
                let colors = row.color_identity.unwrap_or_default();
                let categories = row
                    .card_roles
                    .as_ref()
                    .and_then(|v| v.as_array())
                    .map_or_default(|a| {
                        a.iter()
                            .filter_map(|c| c.as_str().map(str::to_string))
                            .collect()
                    });
                card_facets.insert(oracle_id, (colors, categories));
            }

            let mut tallies: BTreeMap<(&str, String), i64> = BTreeMap::new();
            for sig in signals.iter().filter(|s| s.added > 0) {
                let Some((colors, categories)) = card_facets.get(&sig.card_oracle_id) else {
                    continue;
                };
                let added = i64::from(sig.added);
                for category in categories {
                    add_tally(
                        tallies.entry(("category", category.clone())).or_default(),
                        added,
                    )?;
                }
                if colors.is_empty() {
                    add_tally(
                        tallies.entry(("color", "C".to_string())).or_default(),
                        added,
                    )?;
                } else {
                    for color in colors {
                        add_tally(tallies.entry(("color", color.clone())).or_default(), added)?;
                    }
                }
            }

            for ((facet, key), added) in &tallies {
                query!(
                    r#"INSERT INTO user_week_facet_signal (user_id, week_start, facet, key, added)
                       VALUES ($1, (date_trunc('week', now() AT TIME ZONE 'utc'))::date, $2, $3, $4)
                       ON CONFLICT (user_id, week_start, facet, key) DO UPDATE SET
                           added = user_week_facet_signal.added + EXCLUDED.added"#,
                    user_id,
                    facet,
                    key,
                    int_column(*added)?,
                )
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            }
        }

        // Deck suppression deltas (skips). Ownership is checked per delta; a
        // delta for someone else's deck is dropped silently rather than
        // failing the whole batch. Unskips only clear skip-sourced rows so an
        // undo can't erase a removal suppression.
        for delta in &batch.deck_skips {
            let owner = query!(r#"SELECT user_id FROM decks WHERE id = $1"#, delta.deck_id,)
                .fetch_optional(&mut *tx)
                .await
                .map_err(db)?;
            if owner.map(|row| row.user_id) != Some(user_id) {
                continue;
            }

            if !delta.skipped.is_empty() {
                query!(
                    r#"INSERT INTO deck_card_suppressions (deck_id, oracle_id, source)
                       SELECT $1, unnest($2::uuid[]), 'skip'
                       ON CONFLICT (deck_id, oracle_id) DO UPDATE SET
                           source = EXCLUDED.source,
                           suppressed_at = now()"#,
                    delta.deck_id,
                    &delta.skipped[..],
                )
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            }

            if !delta.unskipped.is_empty() {
                query!(
                    r#"DELETE FROM deck_card_suppressions
                       WHERE deck_id = $1 AND oracle_id = ANY($2) AND source = 'skip'"#,
                    delta.deck_id,
                    &delta.unskipped[..],
                )
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            }

            query!(
                r#"DELETE FROM deck_card_suppressions
                   WHERE deck_id = $1 AND oracle_id IN (
                       SELECT oracle_id FROM deck_card_suppressions
                       WHERE deck_id = $1
                       ORDER BY suppressed_at DESC
                       OFFSET $2
                   )"#,
                delta.deck_id,
                MAX_SUPPRESSIONS_PER_DECK,
            )
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }

        // Pile-end reports. A report for someone else's deck is dropped, like
        // the skip deltas above; only the deck's commander is stored.
        for report in &batch.pile_ends {
            let deck = query!(
                r#"SELECT d.user_id, s.oracle_id AS "commander_oracle_id?"
                   FROM decks d
                   LEFT JOIN scryfall_data s ON s.id = d.commander_id
                   WHERE d.id = $1"#,
                report.deck_id,
            )
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
            let Some(deck) = deck.filter(|row| row.user_id == user_id) else {
                continue;
            };
            query!(
                r#"INSERT INTO pile_end_events (kind, synergy, commander_oracle_id)
                   VALUES ($1, $2, $3)"#,
                report.kind.as_str(),
                report.synergy,
                deck.commander_oracle_id,
            )
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }

        // Handled-error reports. Already vec-truncated and string/count-clamped
        // by the batch-level clamped() above; each entry becomes one row.
        for report in &batch.client_errors {
            query!(
                r#"INSERT INTO client_errors
                       (client_version, platform, screen, component, action, kind, message, count)
                   VALUES ($1, $2, $3, $4, $5, $6, $7, $8)"#,
                report.client_version,
                report.platform,
                report.screen,
                report.component,
                report.action,
                report.kind,
                report.message,
                int_column(report.count)?,
            )
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }

        // Every flush on a platform writes the same row, so it goes last and
        // stays locked only until the commit.
        query!(
            r#"INSERT INTO platform_daily_usage
                   (day, platform, swipes_right, swipes_left, swipes_up, swipes_down, searches, flushes)
               VALUES ((NOW() AT TIME ZONE 'UTC')::date, $1, $2, $3, $4, $5, $6, 1)
               ON CONFLICT (day, platform) DO UPDATE SET
                   swipes_right = platform_daily_usage.swipes_right + EXCLUDED.swipes_right,
                   swipes_left  = platform_daily_usage.swipes_left  + EXCLUDED.swipes_left,
                   swipes_up    = platform_daily_usage.swipes_up    + EXCLUDED.swipes_up,
                   swipes_down  = platform_daily_usage.swipes_down  + EXCLUDED.swipes_down,
                   searches     = platform_daily_usage.searches     + EXCLUDED.searches,
                   flushes      = platform_daily_usage.flushes      + EXCLUDED.flushes"#,
            platform_key(platform),
            right,
            left,
            up,
            down,
            searches,
        )
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        if taking_back {
            query!(
                r#"WITH newer AS (
                       SELECT day,
                              COALESCE(SUM(swipes_right) OVER w, 0) AS right_newer,
                              COALESCE(SUM(swipes_left)  OVER w, 0) AS left_newer,
                              COALESCE(SUM(swipes_up)    OVER w, 0) AS up_newer
                       FROM platform_daily_usage
                       WHERE platform = $1 AND day >= (NOW() AT TIME ZONE 'UTC')::date - 1
                       WINDOW w AS (ORDER BY day DESC ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING)
                   )
                   UPDATE platform_daily_usage p
                   SET swipes_right = p.swipes_right - LEAST(p.swipes_right, GREATEST($2::int8 - n.right_newer, 0)),
                       swipes_left  = p.swipes_left  - LEAST(p.swipes_left,  GREATEST($3::int8 - n.left_newer,  0)),
                       swipes_up    = p.swipes_up    - LEAST(p.swipes_up,    GREATEST($4::int8 - n.up_newer,    0))
                   FROM newer n
                   WHERE p.platform = $1 AND p.day = n.day"#,
                platform_key(platform),
                back_right,
                back_left,
                back_up,
            )
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }

        tx.commit().await.map_err(db)?;

        Ok(())
    }

    async fn insert_lifetime_row(&self, user_id: Uuid) -> Result<(), MetricsError> {
        query!(
            r#"INSERT INTO user_lifetime_counters (user_id)
               VALUES ($1)
               ON CONFLICT (user_id) DO NOTHING"#,
            user_id,
        )
        .execute(&self.pool)
        .await
        .map_err(db)?;

        Ok(())
    }

    async fn increment_decks_created(&self, user_id: Uuid) -> Result<(), MetricsError> {
        query!(
            r#"UPDATE user_lifetime_counters
               SET decks_created = decks_created + 1,
                   updated_at = NOW()
               WHERE user_id = $1"#,
            user_id,
        )
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn increment_decks_completed(&self, user_id: Uuid) -> Result<(), MetricsError> {
        query!(
            r#"UPDATE user_lifetime_counters
               SET decks_completed = decks_completed + 1,
                   updated_at = NOW()
               WHERE user_id = $1"#,
            user_id,
        )
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn record_event(
        &self,
        user_id: Uuid,
        kind: EventKind,
        deck_id: Option<Uuid>,
    ) -> Result<(), MetricsError> {
        let kind_str = kind.as_str();
        query!(
            r#"INSERT INTO user_events (user_id, kind, deck_id)
               VALUES ($1, $2, $3)"#,
            user_id,
            kind_str,
            deck_id,
        )
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn record_audit(&self, user_id: Uuid, action: AuditAction) -> Result<(), MetricsError> {
        let action_str = action.as_str();
        query!(
            r#"INSERT INTO user_audit_log (user_id, action)
               VALUES ($1, $2)"#,
            user_id,
            action_str,
        )
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn record_admin_action(
        &self,
        account_id: Uuid,
        action: AdminAction,
    ) -> Result<(), MetricsError> {
        query!(
            "INSERT INTO admin_action_log (account_id, action) VALUES ($1, $2)",
            account_id,
            action.as_str(),
        )
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn record_crash(&self, report: &HttpCrashReport) -> Result<(), MetricsError> {
        // Client-side truncation is untrusted, so clamp before insert. The
        // crash_id conflict target makes retries (client deletes its crash
        // file only on 2xx) idempotent: exactly one stored row per crash.
        let report = report.clamped();
        query!(
            r#"INSERT INTO crash_reports
                   (crash_id, occurred_at, client_version, platform, message)
               VALUES ($1, $2, $3, $4, $5)
               ON CONFLICT (crash_id) DO NOTHING"#,
            report.crash_id,
            report.occurred_at,
            report.client_version,
            report.platform.as_str(),
            report.message,
        )
        .execute(&self.pool)
        .await
        .map_err(db)?;

        Ok(())
    }

    async fn record_anonymous_event(
        &self,
        session_id: Uuid,
        kind: AnonymousEventKind,
        platform: Option<ClientPlatform>,
    ) -> Result<(), MetricsError> {
        let kind_str = kind.as_str();
        let platform_str = platform.map(|p| p.as_str());
        query!(
            r#"INSERT INTO anonymous_events (session_id, kind, platform)
               VALUES ($1, $2, $3)"#,
            session_id,
            kind_str,
            platform_str,
        )
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn record_anonymous_search(&self) -> Result<(), MetricsError> {
        query!("UPDATE anonymous_searches SET searches = searches + 1")
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn lifetime_counters(&self, user_id: Uuid) -> Result<LifetimeCounters, MetricsError> {
        let row = query!(
            r#"SELECT user_id, swipes_right, swipes_left, swipes_up, swipes_down,
                      searches, decks_created, decks_completed, updated_at
               FROM user_lifetime_counters
               WHERE user_id = $1"#,
            user_id,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;

        // An account whose row was never written (its signup's insert failed, or it was made
        // outside registration) has counted nothing.
        let Some(row) = row else {
            return Ok(LifetimeCounters::zero(user_id, Utc::now()));
        };

        Ok(LifetimeCounters {
            user_id: row.user_id,
            swipes_right: row.swipes_right,
            swipes_left: row.swipes_left,
            swipes_up: row.swipes_up,
            swipes_down: row.swipes_down,
            searches: row.searches,
            decks_created: row.decks_created,
            decks_completed: row.decks_completed,
            updated_at: row.updated_at,
        })
    }

    async fn public_metrics(&self) -> Result<PublicMetrics, MetricsError> {
        let row = sqlx::query!(
            r#"SELECT
                   (COALESCE(SUM(u.swipes_right + u.swipes_left + u.swipes_up + u.swipes_down), 0)
                       + r.swipes_right + r.swipes_left + r.swipes_up + r.swipes_down)::BIGINT AS "cards_swiped!",
                   (COALESCE(SUM(u.searches), 0) + r.searches
                       + COALESCE((SELECT searches FROM anonymous_searches), 0))::BIGINT AS "searches!",
                   (COALESCE(SUM(u.decks_created), 0) + r.decks_created)::BIGINT AS "decks_created!"
               FROM retired_lifetime_counters r
               LEFT JOIN user_lifetime_counters u ON TRUE
               GROUP BY r.id"#
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db)?;

        Ok(PublicMetrics {
            cards_swiped: row.cards_swiped,
            searches: row.searches,
            decks_created: row.decks_created,
        })
    }

    async fn card_stats(&self, oracle_id: Uuid) -> Result<CardStats, MetricsError> {
        // Each count starts on an index: deck_cards by oracle id, scryfall_data by oracle id,
        // and the two signal pools by their primary keys. Leading decks are matched by any
        // printing of the card, since a deck stores the printing it leads with. A deck the card
        // leads is one it is in, and the UNION counts a deck holding it both ways once. The pools
        // are read through scalar subqueries rather than outer joins, so the columns' recorded
        // nullability doesn't depend on the plan the database picks.
        let row = sqlx::query!(
            r#"SELECT
                   (SELECT COUNT(*) FROM (
                        SELECT deck_id FROM deck_cards
                         WHERE oracle_id = $1 AND board = 'deck'
                        UNION
                        SELECT d.id FROM decks d
                          JOIN scryfall_data sd
                            ON sd.id IN (d.commander_id, d.partner_commander_id)
                         WHERE sd.oracle_id = $1
                    ) AS held) AS "in_decks!",
                   (SELECT COUNT(*) FROM deck_cards
                     WHERE oracle_id = $1 AND board = 'deck'
                       AND mvp_at <= NOW() - make_interval(days => $2)) AS "mvp_decks!",
                   (SELECT COUNT(*) FROM decks d
                     WHERE EXISTS (SELECT 1 FROM scryfall_data sd
                                    WHERE sd.oracle_id = $1
                                      AND sd.id IN (d.commander_id, d.partner_commander_id))
                   ) AS "decks_led!",
                   (SELECT shown FROM card_swipe_signal WHERE card_oracle_id = $1) AS "swipe_shown?",
                   (SELECT added FROM card_swipe_signal WHERE card_oracle_id = $1) AS "swipe_added?",
                   (SELECT skipped FROM card_swipe_signal WHERE card_oracle_id = $1) AS "swipe_skipped?",
                   (SELECT maybed FROM card_swipe_signal WHERE card_oracle_id = $1) AS "swipe_maybed?",
                   (SELECT removed FROM card_swipe_signal WHERE card_oracle_id = $1) AS "swipe_removed?",
                   (SELECT shown FROM commander_select_signal WHERE commander_oracle_id = $1) AS "pick_shown?",
                   (SELECT selected FROM commander_select_signal WHERE commander_oracle_id = $1) AS "pick_selected?""#,
            oracle_id,
            MVP_VESTING_DAYS,
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db)?;

        let swipes = match (
            row.swipe_shown,
            row.swipe_added,
            row.swipe_skipped,
            row.swipe_maybed,
            row.swipe_removed,
        ) {
            (Some(shown), Some(added), Some(skipped), Some(maybed), Some(removed)) => {
                Some(HttpCardSwipes {
                    shown: count(shown)?,
                    added: count(added)?,
                    skipped: count(skipped)?,
                    maybed: count(maybed)?,
                    removed: count(removed)?,
                })
            }
            _ => None,
        };
        let commander_picks = match (row.pick_shown, row.pick_selected) {
            (Some(shown), Some(selected)) => Some(HttpCommanderPicks {
                shown: count(shown)?,
                selected: count(selected)?,
            }),
            _ => None,
        };
        Ok(CardStats {
            in_decks: count(row.in_decks)?,
            mvp_decks: count(row.mvp_decks)?,
            swipes,
            decks_led: count(row.decks_led)?,
            commander_picks,
        })
    }

    async fn touch_last_active(&self, user_id: Uuid) -> Result<(), MetricsError> {
        query!(
            r#"UPDATE users
               SET last_active_at = NOW()
               WHERE id = $1"#,
            user_id,
        )
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn mark_user_first_swiped(&self, user_id: Uuid) -> Result<bool, MetricsError> {
        let result = query!(
            r#"UPDATE users
               SET first_swiped_at = NOW()
               WHERE id = $1 AND first_swiped_at IS NULL"#,
            user_id,
        )
        .execute(&self.pool)
        .await
        .map_err(db)?;

        Ok(result.rows_affected() > 0)
    }

    async fn mark_deck_first_completed(&self, deck_id: Uuid) -> Result<bool, MetricsError> {
        let result = query!(
            r#"UPDATE decks
               SET first_completed_at = NOW()
               WHERE id = $1 AND first_completed_at IS NULL"#,
            deck_id,
        )
        .execute(&self.pool)
        .await
        .map_err(db)?;

        Ok(result.rows_affected() > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn int_column_passes_tallies_that_fit() {
        assert!(matches!(
            int_column(HttpUsageBatch::MAX_PER_FLUSH),
            Ok(10_000)
        ));
        assert!(matches!(int_column(-5_i64), Ok(-5)));
    }

    #[test]
    fn add_tally_adds_and_rejects_overflow() {
        let mut total = 5;
        assert!(add_tally(&mut total, 7).is_ok());
        assert_eq!(total, 12);
        let mut full = i64::MAX;
        assert!(add_tally(&mut full, 1).is_err());
        assert_eq!(full, i64::MAX);
    }

    #[test]
    fn int_column_rejects_tallies_past_i32() {
        assert!(int_column(u32::MAX).is_err());
        assert!(int_column(i64::MAX).is_err());
    }
}
