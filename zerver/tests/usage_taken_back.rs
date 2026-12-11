//! A usage batch's `taken_back` subtracts the swipes and signals an undo took
//! back after they flushed, from every counter and signal the swipe raised,
//! never below zero and never making a row.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    reason = "a test: helpers outside #[test] fns unwrap, and a panic is the failure report"
)]

mod common;

use axum::http::StatusCode;
use common::{TestApp, card, seed_cards};
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;
use zwipe_core::http::paths::{DECK_ROUTE, RECORD_USAGE_ROUTE};

/// Every count a right swipe on the Add stack and a swipe select pick raise,
/// in a fixed order; `None` where the row doesn't exist.
const COUNTS: &str = "SELECT
    (SELECT swipes_right FROM user_lifetime_counters WHERE user_id = $1),
    (SELECT swipes_right FROM user_daily_activity
      WHERE user_id = $1 AND day = (NOW() AT TIME ZONE 'UTC')::date),
    (SELECT swipes_right::bigint FROM platform_daily_usage
      WHERE day = (NOW() AT TIME ZONE 'UTC')::date AND platform = 'unknown'),
    (SELECT swipes_right::bigint FROM user_week_signal WHERE user_id = $1),
    (SELECT added::bigint FROM user_week_signal WHERE user_id = $1),
    (SELECT removed::bigint FROM user_week_signal WHERE user_id = $1),
    (SELECT shown FROM commander_card_signal
      WHERE commander_oracle_id = $2 AND card_oracle_id = $3),
    (SELECT added FROM commander_card_signal
      WHERE commander_oracle_id = $2 AND card_oracle_id = $3),
    (SELECT added FROM user_card_signal
      WHERE user_id = $1 AND commander_oracle_id = $2 AND card_oracle_id = $3),
    (SELECT shown FROM card_swipe_signal WHERE card_oracle_id = $3),
    (SELECT added FROM card_swipe_signal WHERE card_oracle_id = $3),
    (SELECT removed FROM card_swipe_signal WHERE card_oracle_id = $3),
    (SELECT selected FROM commander_select_signal WHERE commander_oracle_id = $2)";

/// A Commander deck led by `commander` for the account signed in as `token`.
async fn commander_deck(app: &TestApp, pool: &sqlx::PgPool, token: &str, commander: Uuid) -> Uuid {
    let (status, deck) = app
        .post(
            DECK_ROUTE,
            json!({ "name": "Undo", "format": "commander" }),
            Some(token),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "create: {deck}");
    let deck_id = Uuid::parse_str(deck.get("id").and_then(Value::as_str).unwrap()).unwrap();
    sqlx::query("UPDATE decks SET commander_id = $1 WHERE id = $2")
        .bind(commander)
        .bind(deck_id)
        .execute(pool)
        .await
        .unwrap();
    deck_id
}

/// Bolt's signal in `deck`: `added` adds and `removed` removals.
fn bolt_in(bolt: Uuid, deck: Uuid, added: u32, removed: u32) -> Value {
    json!({
        "card_oracle_id": bolt, "deck_id": deck,
        "shown": added, "added": added, "skipped": 0, "maybed": 0, "removed": removed
    })
}

/// One account with a Commander deck led by Atraxa, and Lightning Bolt to swipe.
struct Fixture {
    app: TestApp,
    pool: sqlx::PgPool,
    token: String,
    user_id: Uuid,
    deck_id: Uuid,
    atraxa_id: Uuid,
    atraxa: Uuid,
    bolt: Uuid,
}

impl Fixture {
    async fn new(pool: sqlx::PgPool, username: &str) -> Self {
        let app = TestApp::new(pool.clone());
        let (token, uid) = app.register(username).await;
        let atraxa = card("Atraxa, Praetors' Voice");
        let atraxa_id = atraxa.id();
        let atraxa_oracle = atraxa.oracle_id().unwrap();
        let bolt = card("Lightning Bolt");
        let bolt_oracle = bolt.oracle_id().unwrap();
        seed_cards(&pool, &[atraxa, bolt]).await;
        let deck_id = commander_deck(&app, &pool, &token, atraxa_id).await;
        let user_id = Uuid::parse_str(&uid).unwrap();
        // Registration starts the lifetime row in the background; the flushes
        // below need it there first.
        sqlx::query(
            "INSERT INTO user_lifetime_counters (user_id) VALUES ($1) ON CONFLICT DO NOTHING",
        )
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();
        Self {
            app,
            pool,
            token,
            user_id,
            deck_id,
            atraxa_id,
            atraxa: atraxa_oracle,
            bolt: bolt_oracle,
        }
    }

    /// Bolt's signal in the deck: `added` adds and `removed` removals.
    fn bolt_signal(&self, added: u32, removed: u32) -> Value {
        bolt_in(self.bolt, self.deck_id, added, removed)
    }

    /// Atraxa picked `selected` times on swipe select.
    fn atraxa_pick(&self, selected: u32) -> Value {
        json!({ "commander_oracle_id": self.atraxa, "shown": selected, "selected": selected, "skipped": 0 })
    }

    /// Sends `right` right swipes with Bolt's and Atraxa's signals, taking back `taken_back`.
    async fn flush(&self, right: u32, signals: Value, select: Value, taken_back: Value) {
        self.post(
            &self.token,
            json!({
                "swipes_right": right, "swipes_left": 0, "swipes_up": 0, "swipes_down": 0,
                "searches": 0, "signals": signals, "select_signals": select,
                "taken_back": taken_back
            }),
        )
        .await;
    }

    /// Posts `batch` as the account signed in as `token`.
    async fn post(&self, token: &str, batch: Value) {
        let (status, body) = self.app.post(RECORD_USAGE_ROUTE, batch, Some(token)).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "usage flush: {body}");
    }

    async fn counts(&self) -> Vec<Option<i64>> {
        let row = sqlx::query(COUNTS)
            .bind(self.user_id)
            .bind(self.atraxa)
            .bind(self.bolt)
            .fetch_one(&self.pool)
            .await
            .unwrap();
        (0..row.len()).map(|i| row.get(i)).collect()
    }
}

#[sqlx::test]
async fn an_undo_after_the_send_puts_every_count_back(pool: sqlx::PgPool) {
    let f = Fixture::new(pool, "undoafter").await;
    f.flush(
        2,
        json!([f.bolt_signal(2, 1)]),
        json!([f.atraxa_pick(2)]),
        json!({}),
    )
    .await;
    let before = f.counts().await;

    f.flush(
        1,
        json!([f.bolt_signal(1, 1)]),
        json!([f.atraxa_pick(1)]),
        json!({}),
    )
    .await;
    assert_ne!(f.counts().await, before, "the second flush counts");

    f.flush(
        0,
        json!([]),
        json!([]),
        json!({
            "swipes_right": 1,
            "signals": [f.bolt_signal(1, 1)],
            "select_signals": [f.atraxa_pick(1)]
        }),
    )
    .await;
    assert_eq!(f.counts().await, before, "every count is back");
}

#[sqlx::test]
async fn a_correction_stops_at_zero_and_makes_no_row(pool: sqlx::PgPool) {
    let f = Fixture::new(pool, "undopast").await;
    f.flush(1, json!([f.bolt_signal(1, 0)]), json!([]), json!({}))
        .await;

    f.flush(
        0,
        json!([]),
        json!([]),
        json!({
            "swipes_right": 5,
            "signals": [f.bolt_signal(5, 3)],
            "select_signals": [f.atraxa_pick(5)]
        }),
    )
    .await;
    let counts = f.counts().await;
    let (select, rows) = counts.split_last().unwrap();
    assert!(
        rows.iter().all(|count| *count == Some(0)),
        "every count stops at zero: {counts:?}"
    );
    assert_eq!(*select, None, "no select row is made");
}

#[sqlx::test]
async fn a_batch_from_an_app_without_taken_back_counts_as_before(pool: sqlx::PgPool) {
    let f = Fixture::new(pool, "oldapp").await;
    let before = f.counts().await;
    f.post(
        &f.token,
        json!({
            "swipes_right": 1, "swipes_left": 0, "swipes_up": 0, "swipes_down": 0,
            "searches": 0, "signals": [f.bolt_signal(1, 0)]
        }),
    )
    .await;
    let after = f.counts().await;
    assert_eq!(
        after.first(),
        Some(&Some(1)),
        "the swipe counts: {before:?} -> {after:?}"
    );
    assert_eq!(after.get(7), Some(&Some(1)), "and Bolt's add: {after:?}");
}

#[sqlx::test]
async fn a_take_back_never_lowers_what_another_user_swiped(pool: sqlx::PgPool) {
    let f = Fixture::new(pool, "takesback").await;
    let (other, _) = f.app.register("keepsswipes").await;
    let other_deck = commander_deck(&f.app, &f.pool, &other, f.atraxa_id).await;
    let swipe = |deck, added| {
        json!({
            "swipes_right": added, "swipes_left": 0, "swipes_up": 0, "swipes_down": 0,
            "searches": 0, "signals": [bolt_in(f.bolt, deck, added, 0)]
        })
    };
    f.post(&other, swipe(other_deck, 3)).await;
    f.post(&f.token, swipe(f.deck_id, 1)).await;

    f.flush(
        0,
        json!([]),
        json!([]),
        json!({ "swipes_right": 5, "signals": [f.bolt_signal(5, 0)] }),
    )
    .await;
    let pooled: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT added FROM commander_card_signal
                  WHERE commander_oracle_id = $1 AND card_oracle_id = $2),
                (SELECT added FROM card_swipe_signal WHERE card_oracle_id = $2)",
    )
    .bind(f.atraxa)
    .bind(f.bolt)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(
        pooled,
        (3, 3),
        "only this user's one add comes off the pool"
    );
    let counts = f.counts().await;
    assert_eq!(
        counts.get(8),
        Some(&Some(0)),
        "its own row empties: {counts:?}"
    );
}

#[sqlx::test]
async fn an_undo_across_midnight_takes_back_from_the_week_and_day_the_add_counted_in(
    pool: sqlx::PgPool,
) {
    let f = Fixture::new(pool, "undomidnight").await;
    f.flush(1, json!([f.bolt_signal(1, 0)]), json!([]), json!({}))
        .await;
    // The add counted before the week and the day rolled over.
    for moved in [
        "UPDATE user_week_signal SET week_start = week_start - 7 WHERE user_id = $1",
        "UPDATE user_daily_activity SET day = day - 1 WHERE user_id = $1",
    ] {
        sqlx::query(moved)
            .bind(f.user_id)
            .execute(&f.pool)
            .await
            .unwrap();
    }
    sqlx::query("UPDATE platform_daily_usage SET day = day - 1 WHERE platform = 'unknown'")
        .execute(&f.pool)
        .await
        .unwrap();

    f.flush(
        0,
        json!([]),
        json!([]),
        json!({ "swipes_right": 1, "signals": [f.bolt_signal(1, 0)] }),
    )
    .await;
    let totals: (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT COALESCE(SUM(added), 0)::int8 FROM user_week_signal WHERE user_id = $1),
                (SELECT COALESCE(SUM(swipes_right), 0)::int8 FROM user_week_signal WHERE user_id = $1),
                (SELECT COALESCE(SUM(swipes_right), 0)::int8 FROM user_daily_activity WHERE user_id = $1),
                (SELECT COALESCE(SUM(swipes_right), 0)::int8 FROM platform_daily_usage WHERE platform = 'unknown')",
    )
    .bind(f.user_id)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(
        totals,
        (0, 0, 0, 0),
        "Activity's ADDED, the week's swipes, the day's and the platform's are all back: {totals:?}"
    );
}

/// One card's signal in `deck` with every outcome given.
fn signal_in(card: Uuid, deck: Uuid, [added, skipped, maybed, removed]: [u32; 4]) -> Value {
    json!({
        "card_oracle_id": card, "deck_id": deck,
        "shown": added.saturating_add(skipped).saturating_add(maybed),
        "added": added, "skipped": skipped, "maybed": maybed, "removed": removed
    })
}

/// The account's added, skipped, maybed and removed counts on the database's
/// UTC day.
const TODAY: &str = "SELECT COALESCE(SUM(added), 0)::int8, COALESCE(SUM(skipped), 0)::int8,
            COALESCE(SUM(maybed), 0)::int8, COALESCE(SUM(removed), 0)::int8
     FROM user_daily_activity
     WHERE user_id = $1 AND day = (NOW() AT TIME ZONE 'UTC')::date";

/// The account's added, skipped, maybed and removed counts over every day.
const EVERY_DAY: &str = "SELECT COALESCE(SUM(added), 0)::int8, COALESCE(SUM(skipped), 0)::int8,
            COALESCE(SUM(maybed), 0)::int8, COALESCE(SUM(removed), 0)::int8
     FROM user_daily_activity WHERE user_id = $1";

/// Runs `counts`, one of [`TODAY`] and [`EVERY_DAY`], for the fixture's account.
async fn day_outcomes(f: &Fixture, counts: &'static str) -> (i64, i64, i64, i64) {
    sqlx::query_as(counts)
        .bind(f.user_id)
        .fetch_one(&f.pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn a_flush_counts_its_signals_as_the_days_outcomes(pool: sqlx::PgPool) {
    let f = Fixture::new(pool, "dayoutcomes").await;
    f.flush(3, json!([]), json!([]), json!({})).await;
    assert_eq!(
        day_outcomes(&f, TODAY).await,
        (0, 0, 0, 0),
        "swipes with no signal are no outcome"
    );

    f.flush(
        2,
        json!([signal_in(f.bolt, f.deck_id, [2, 1, 1, 1])]),
        json!([]),
        json!({}),
    )
    .await;
    assert_eq!(day_outcomes(&f, TODAY).await, (2, 1, 1, 1));

    f.flush(
        1,
        json!([signal_in(f.bolt, f.deck_id, [1, 0, 2, 0])]),
        json!([]),
        json!({}),
    )
    .await;
    assert_eq!(
        day_outcomes(&f, TODAY).await,
        (3, 1, 3, 1),
        "a second flush adds to the day"
    );
    let week: (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT added::int8, skipped::int8, maybed::int8, removed::int8
         FROM user_week_signal WHERE user_id = $1",
    )
    .bind(f.user_id)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(week, (3, 1, 3, 1), "the day's outcomes are the week's");
}

#[sqlx::test]
async fn an_undo_takes_the_days_outcomes_back_and_stops_at_zero(pool: sqlx::PgPool) {
    let f = Fixture::new(pool, "dayundo").await;
    f.flush(
        2,
        json!([signal_in(f.bolt, f.deck_id, [2, 1, 1, 1])]),
        json!([]),
        json!({}),
    )
    .await;

    f.flush(
        0,
        json!([]),
        json!([]),
        json!({ "signals": [signal_in(f.bolt, f.deck_id, [1, 0, 1, 1])] }),
    )
    .await;
    assert_eq!(
        day_outcomes(&f, TODAY).await,
        (1, 1, 0, 0),
        "what the undo took back is off the day"
    );

    f.flush(
        0,
        json!([]),
        json!([]),
        json!({ "signals": [signal_in(f.bolt, f.deck_id, [5, 5, 5, 5])] }),
    )
    .await;
    assert_eq!(
        day_outcomes(&f, TODAY).await,
        (0, 0, 0, 0),
        "every outcome stops at zero"
    );
}

#[sqlx::test]
async fn an_undo_across_midnight_takes_the_outcome_back_from_yesterday(pool: sqlx::PgPool) {
    let f = Fixture::new(pool, "dayundomidnight").await;
    f.flush(
        2,
        json!([signal_in(f.bolt, f.deck_id, [2, 1, 0, 0])]),
        json!([]),
        json!({}),
    )
    .await;
    // The swipes counted before the day rolled over.
    sqlx::query("UPDATE user_daily_activity SET day = day - 1 WHERE user_id = $1")
        .bind(f.user_id)
        .execute(&f.pool)
        .await
        .unwrap();
    f.flush(
        1,
        json!([signal_in(f.bolt, f.deck_id, [1, 0, 0, 0])]),
        json!([]),
        json!({}),
    )
    .await;

    // Two adds come back: today's one first, then one of yesterday's two.
    f.flush(
        0,
        json!([]),
        json!([]),
        json!({ "signals": [signal_in(f.bolt, f.deck_id, [2, 0, 0, 0])] }),
    )
    .await;
    assert_eq!(
        day_outcomes(&f, TODAY).await,
        (0, 0, 0, 0),
        "today gives up its add first"
    );
    assert_eq!(
        day_outcomes(&f, EVERY_DAY).await,
        (1, 1, 0, 0),
        "yesterday gives up the rest and keeps what was not taken back"
    );
}
