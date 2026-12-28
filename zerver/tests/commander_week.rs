//! Commander swipes in the user's own week: a pick counts as added, a pass as
//! skipped and a save as maybed, on Home and in Activity, and an undo takes
//! each back. The pooled candidate counts never see a save.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a test: helpers outside #[test] fns unwrap, index replies, and a panic is the failure report"
)]

mod common;

use axum::http::{HeaderName, Method, StatusCode};
use common::{TestApp, card, seed_cards};
use serde_json::{Value, json};
use uuid::Uuid;
use zwipe_core::http::endpoint::TIME_ZONE_HEADER;
use zwipe_core::http::paths::{ACTIVITY_ROUTE, HOME_ROUTE, RECORD_USAGE_ROUTE};

/// Added, skipped, maybed and removed.
type Outcomes = [u64; 4];

/// The three tables that keep the user's outcomes, summed.
const KEPT: [&str; 3] = [
    "user_week_signal",
    "user_daily_activity",
    "user_activity_buckets",
];

/// One account with a deck, a commander to swipe and a card to add.
struct Fixture {
    app: TestApp,
    pool: sqlx::PgPool,
    token: String,
    user: Uuid,
    deck: Uuid,
    atraxa: Uuid,
    bolt: Uuid,
}

/// Outcomes out of a reply's object.
fn outcomes(value: &Value) -> Outcomes {
    ["added", "skipped", "maybed", "removed"].map(|name| value[name].as_u64().unwrap())
}

impl Fixture {
    async fn new(pool: sqlx::PgPool, username: &str) -> Self {
        let app = TestApp::new(pool.clone());
        let (token, id) = app.register_verified(username).await;
        let user = Uuid::parse_str(&id).unwrap();
        // Registration starts the lifetime row in the background; the flushes
        // need it there first.
        sqlx::query(
            "INSERT INTO user_lifetime_counters (user_id) VALUES ($1) ON CONFLICT DO NOTHING",
        )
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();
        // Every day reads from the buckets.
        sqlx::query("UPDATE user_activity_cutover SET day = (now() AT TIME ZONE 'UTC')::date - 60")
            .execute(&pool)
            .await
            .unwrap();
        let (atraxa, bolt) = (card("Atraxa, Praetors' Voice"), card("Lightning Bolt"));
        let ids = (atraxa.oracle_id().unwrap(), bolt.oracle_id().unwrap());
        seed_cards(&pool, &[atraxa, bolt]).await;
        let deck = app.create_deck(&token, "Burn", "modern").await;
        Self {
            app,
            pool,
            token,
            user,
            deck,
            atraxa: ids.0,
            bolt: ids.1,
        }
    }

    /// `picked`, `passed` and `saved` swipes on Atraxa, as a client sends them.
    fn atraxa([picked, passed, saved]: [u32; 3], id: Uuid) -> Value {
        json!({ "commander_oracle_id": id, "shown": picked.saturating_add(passed),
                "selected": picked, "skipped": passed, "maybed": saved })
    }

    /// Posts one flush.
    async fn post(&self, batch: &Value) {
        let (status, body) = self
            .app
            .post(RECORD_USAGE_ROUTE, batch.clone(), Some(&self.token))
            .await;
        assert_eq!(status, StatusCode::NO_CONTENT, "usage flush: {body}");
    }

    /// Commander swipes as one flush: picked, passed and saved.
    async fn swipe(&self, swipes: [u32; 3]) {
        self.post(&json!({
            "swipes_right": swipes[0], "swipes_left": swipes[1], "swipes_up": swipes[2],
            "swipes_down": 0, "searches": 0,
            "select_signals": [Self::atraxa(swipes, self.atraxa)]
        }))
        .await;
    }

    /// The same swipes undone after their flush.
    async fn undo(&self, swipes: [u32; 3]) {
        self.post(&json!({
            "swipes_right": 0, "swipes_left": 0, "swipes_up": 0, "swipes_down": 0,
            "searches": 0,
            "taken_back": {
                "swipes_right": swipes[0], "swipes_left": swipes[1], "swipes_up": swipes[2],
                "select_signals": [Self::atraxa(swipes, self.atraxa)]
            }
        }))
        .await;
    }

    /// Bolt skipped `skips` times on the deck's Add pile.
    async fn skip_bolt(&self, skips: u32) {
        self.post(&json!({
            "swipes_right": 0, "swipes_left": skips, "swipes_up": 0, "swipes_down": 0,
            "searches": 0,
            "signals": [{ "card_oracle_id": self.bolt, "deck_id": self.deck, "shown": skips,
                          "added": 0, "skipped": skips, "maybed": 0, "removed": 0 }]
        }))
        .await;
    }

    /// Moves everything counted so far `days` back.
    async fn age(&self, days: i32) {
        for moved in [
            "UPDATE user_activity_buckets SET bucket = bucket - make_interval(days => $2) WHERE user_id = $1",
            "UPDATE user_daily_activity SET day = day - $2 WHERE user_id = $1",
        ] {
            sqlx::query(moved)
                .bind(self.user)
                .bind(days)
                .execute(&self.pool)
                .await
                .unwrap();
        }
    }

    /// Forgets the outcomes counted so far, as a server from before commander
    /// outcomes would have left its commander swipes.
    async fn forget_outcomes(&self) {
        for table in KEPT {
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "UPDATE {table} SET added = 0, skipped = 0, maybed = 0 WHERE user_id = $1"
            )))
            .bind(self.user)
            .execute(&self.pool)
            .await
            .unwrap();
        }
    }

    async fn get(&self, path: &str, zone: Option<&str>) -> Value {
        let headers: Vec<(HeaderName, String)> = zone
            .map(|zone| (HeaderName::from_static(TIME_ZONE_HEADER), zone.to_owned()))
            .into_iter()
            .collect();
        let (status, _, body) = self
            .app
            .send_raw(Method::GET, path, None, Some(&self.token), &headers)
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body
    }

    /// Home's days in `zone`, oldest first.
    async fn week(&self, zone: Option<&str>) -> Vec<(String, Outcomes)> {
        self.get(HOME_ROUTE, zone).await["week"]
            .as_array()
            .unwrap()
            .iter()
            .map(|day| {
                (
                    day["day"].as_str().unwrap().to_owned(),
                    outcomes(&day["outcomes"]),
                )
            })
            .collect()
    }

    /// Every table's outcomes, which one flush writes alike.
    async fn kept(&self) -> [[i64; 3]; 3] {
        let mut all = [[0; 3]; 3];
        for (kept, table) in all.iter_mut().zip(KEPT) {
            let (added, skipped, maybed) = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "SELECT COALESCE(sum(added), 0)::int8, COALESCE(sum(skipped), 0)::int8,
                        COALESCE(sum(maybed), 0)::int8 FROM {table} WHERE user_id = $1"
            )))
            .bind(self.user)
            .fetch_one(&self.pool)
            .await
            .unwrap();
            *kept = [added, skipped, maybed];
        }
        all
    }

    /// Atraxa's pooled row: shown, selected and skipped.
    async fn pooled(&self) -> Option<(i64, i64, i64)> {
        sqlx::query_as(
            "SELECT shown, selected, skipped FROM commander_select_signal
             WHERE commander_oracle_id = $1",
        )
        .bind(self.atraxa)
        .fetch_optional(&self.pool)
        .await
        .unwrap()
    }

    /// Today in `zone` plus `days`.
    async fn day(&self, zone: &str, days: i32) -> String {
        sqlx::query_scalar("SELECT ((now() AT TIME ZONE $1)::date + $2)::text")
            .bind(zone)
            .bind(days)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }
}

#[sqlx::test]
async fn commander_swipes_alone_fill_home_and_activity(pool: sqlx::PgPool) {
    let f = Fixture::new(pool, "onlycommanders").await;
    f.swipe([1, 4, 2]).await;

    for zone in [None, Some("Pacific/Auckland")] {
        let today = f.day(zone.unwrap_or("UTC"), 0).await;
        assert_eq!(f.week(zone).await, [(today.clone(), [1, 4, 2, 0])]);
        let activity = f.get(ACTIVITY_ROUTE, zone).await;
        assert_eq!(activity["days"][0]["day"], json!(today), "{activity}");
        assert_eq!(activity["days"][0]["swipes"], 7, "{activity}");
        assert_eq!(outcomes(&activity["outcomes"]), [1, 4, 2, 0], "{activity}");
    }
}

#[sqlx::test]
async fn a_user_with_no_commander_swipe_keeps_their_numbers(pool: sqlx::PgPool) {
    let f = Fixture::new(pool, "onlycards").await;
    f.skip_bolt(3).await;
    let today = f.day("UTC", 0).await;
    assert_eq!(f.week(None).await, [(today, [0, 3, 0, 0])]);
    assert_eq!(f.pooled().await, None);
}

#[sqlx::test]
async fn last_weeks_commanders_stay_on_their_day(pool: sqlx::PgPool) {
    let f = Fixture::new(pool, "lastweek").await;
    f.swipe([0, 2, 1]).await;
    f.age(7).await;
    f.swipe([1, 0, 0]).await;

    for zone in [None, Some("Etc/UTC")] {
        assert_eq!(
            f.week(zone).await,
            [
                (f.day("UTC", -7).await, [0, 2, 1, 0]),
                (f.day("UTC", 0).await, [1, 0, 0, 0]),
            ],
            "{zone:?}"
        );
    }
}

#[sqlx::test]
async fn swipes_either_side_of_midnight_land_on_their_own_local_day(pool: sqlx::PgPool) {
    for zone in ["Asia/Kathmandu", "America/Los_Angeles"] {
        let f = Fixture::new(pool.clone(), &zone.replace('/', "")[..10]).await;
        // The quarter hours before and after the zone's last midnight.
        for (swipes, minutes) in [([0, 1, 0], -15), ([0, 0, 1], 0)] {
            f.swipe(swipes).await;
            sqlx::query(
                "UPDATE user_activity_buckets
                 SET bucket = (now() AT TIME ZONE $2)::date::timestamp AT TIME ZONE $2
                              + make_interval(mins => $3)
                 WHERE user_id = $1 AND bucket = (SELECT max(bucket) FROM user_activity_buckets
                                                  WHERE user_id = $1)",
            )
            .bind(f.user)
            .bind(zone)
            .bind(minutes)
            .execute(&f.pool)
            .await
            .unwrap();
        }
        assert_eq!(
            f.week(Some(zone)).await,
            [
                (f.day(zone, -1).await, [0, 1, 0, 0]),
                (f.day(zone, 0).await, [0, 0, 1, 0]),
            ],
            "{zone}"
        );
    }
}

#[sqlx::test]
async fn an_undo_takes_each_commander_outcome_back(pool: sqlx::PgPool) {
    let f = Fixture::new(pool, "undoes").await;
    f.skip_bolt(2).await;
    f.swipe([1, 3, 2]).await;
    f.undo([1, 1, 1]).await;
    assert_eq!(f.kept().await, [[0, 4, 1]; 3]);
    assert_eq!(f.pooled().await, Some((2, 0, 2)));

    // Past midnight, the undo finds the day the swipe counted on.
    f.age(1).await;
    f.undo([0, 0, 1]).await;
    assert_eq!(f.kept().await, [[0, 4, 0]; 3]);
}

#[sqlx::test]
async fn a_save_and_its_undo_never_reach_the_pooled_counts(pool: sqlx::PgPool) {
    let f = Fixture::new(pool, "saver").await;
    f.swipe([0, 0, 1]).await;
    assert_eq!(f.kept().await, [[0, 0, 1]; 3]);
    assert_eq!(f.pooled().await, None, "a save makes no pooled row");
    f.undo([0, 0, 1]).await;
    assert_eq!(f.kept().await, [[0, 0, 0]; 3]);
    assert_eq!(f.pooled().await, None);

    f.swipe([1, 1, 0]).await;
    f.swipe([0, 0, 3]).await;
    f.swipe([0, 1, 2]).await;
    assert_eq!(f.pooled().await, Some((3, 1, 2)), "nor moves one");
    let budget: i64 =
        sqlx::query_scalar("SELECT sum(shown)::int8 FROM usage_signal_budget WHERE user_id = $1")
            .bind(f.user)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(budget, 3, "nor spends the pool's daily budget");
}

#[sqlx::test]
async fn a_flush_from_an_app_without_saves_counts_its_picks_and_passes(pool: sqlx::PgPool) {
    let f = Fixture::new(pool, "olderapp").await;
    f.post(&json!({
        "swipes_right": 1, "swipes_left": 2, "swipes_up": 1, "swipes_down": 0, "searches": 0,
        "select_signals": [{ "commander_oracle_id": f.atraxa, "shown": 3,
                             "selected": 1, "skipped": 2 }]
    }))
    .await;
    assert_eq!(f.kept().await, [[1, 2, 0]; 3]);
    assert_eq!(f.pooled().await, Some((3, 1, 2)));
}

#[sqlx::test]
async fn undoing_a_swipe_from_before_outcomes_counted_leaves_other_days_alone(pool: sqlx::PgPool) {
    let f = Fixture::new(pool, "beforeupdate").await;
    // Today's commander swipes left no outcome; yesterday's cards did.
    f.swipe([1, 1, 1]).await;
    f.forget_outcomes().await;
    sqlx::query(
        "INSERT INTO user_daily_activity (user_id, day, swipes_right, swipes_left, swipes_up,
                                          added, skipped, maybed)
         VALUES ($1, (now() AT TIME ZONE 'UTC')::date - 1, 5, 5, 5, 5, 5, 5)",
    )
    .bind(f.user)
    .execute(&f.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO user_activity_buckets (user_id, bucket, swipes_right, swipes_left, swipes_up,
                                            added, skipped, maybed)
         VALUES ($1, ((now() AT TIME ZONE 'UTC')::date - 1)::timestamp AT TIME ZONE 'UTC',
                 5, 5, 5, 5, 5, 5)",
    )
    .bind(f.user)
    .execute(&f.pool)
    .await
    .unwrap();

    f.undo([1, 1, 1]).await;
    assert_eq!(f.kept().await, [[0, 0, 0], [5, 5, 5], [5, 5, 5]]);
}

#[sqlx::test]
async fn a_flush_sent_twice_counts_its_commanders_twice_as_it_does_its_swipes(pool: sqlx::PgPool) {
    let f = Fixture::new(pool, "twice").await;
    for _ in 0..2 {
        f.swipe([1, 2, 1]).await;
    }
    assert_eq!(f.kept().await, [[2, 4, 2]; 3]);
    let swipes: (i64, i64, i64) = sqlx::query_as(
        "SELECT swipes_right, swipes_left, swipes_up FROM user_daily_activity WHERE user_id = $1",
    )
    .bind(f.user)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(swipes, (2, 4, 2));
    // An undo sent twice takes no more than there is.
    for _ in 0..3 {
        f.undo([1, 2, 1]).await;
    }
    assert_eq!(f.kept().await, [[0, 0, 0]; 3]);
}
