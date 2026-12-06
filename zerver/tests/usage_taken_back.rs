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

/// One account with a Commander deck led by Atraxa, and Lightning Bolt to swipe.
struct Fixture {
    app: TestApp,
    pool: sqlx::PgPool,
    token: String,
    user_id: Uuid,
    deck_id: Uuid,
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
        let (status, deck) = app
            .post(
                DECK_ROUTE,
                json!({ "name": "Undo", "format": "commander" }),
                Some(&token),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "create: {deck}");
        let deck_id = Uuid::parse_str(deck.get("id").and_then(Value::as_str).unwrap()).unwrap();
        sqlx::query("UPDATE decks SET commander_id = $1 WHERE id = $2")
            .bind(atraxa_id)
            .bind(deck_id)
            .execute(&pool)
            .await
            .unwrap();
        Self {
            app,
            pool,
            token,
            user_id: Uuid::parse_str(&uid).unwrap(),
            deck_id,
            atraxa: atraxa_oracle,
            bolt: bolt_oracle,
        }
    }

    /// Bolt's signal in the deck: `added` adds and `removed` removals.
    fn bolt_signal(&self, added: u32, removed: u32) -> Value {
        json!({
            "card_oracle_id": self.bolt, "deck_id": self.deck_id,
            "shown": added, "added": added, "skipped": 0, "maybed": 0, "removed": removed
        })
    }

    /// Atraxa picked `selected` times on swipe select.
    fn atraxa_pick(&self, selected: u32) -> Value {
        json!({ "commander_oracle_id": self.atraxa, "shown": selected, "selected": selected, "skipped": 0 })
    }

    /// Sends `right` right swipes with Bolt's and Atraxa's signals, taking back `taken_back`.
    async fn flush(&self, right: u32, signals: Value, select: Value, taken_back: Value) {
        let (status, body) = self
            .app
            .post(
                RECORD_USAGE_ROUTE,
                json!({
                    "swipes_right": right, "swipes_left": 0, "swipes_up": 0, "swipes_down": 0,
                    "searches": 0, "signals": signals, "select_signals": select,
                    "taken_back": taken_back
                }),
                Some(&self.token),
            )
            .await;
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
