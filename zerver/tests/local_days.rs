//! Activity and Home in the days of the zone the client names, read from the 15 minute buckets
//! the usage flush writes beside each UTC day.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a test: helpers outside #[test] fns unwrap, index replies, and a panic is the failure report"
)]

mod common;

use axum::http::{HeaderName, Method, StatusCode};
use common::{TEST_ORIGIN, TestApp};
use serde_json::{Value, json};
use uuid::Uuid;
use zwipe::domain::upkeep::ports::UpkeepRepository;
use zwipe::domain::upkeep::services::ACTIVITY_BUCKET_RETENTION_DAYS;
use zwipe::outbound::sqlx::postgres::Postgres;
use zwipe_core::http::endpoint::TIME_ZONE_HEADER;
use zwipe_core::http::paths::{ACTIVITY_ROUTE, HOME_ROUTE, RECORD_USAGE_ROUTE};

/// One account, with its lifetime row in place for the flushes.
async fn account(app: &TestApp, username: &str) -> (String, Uuid) {
    let (token, id) = app.register_verified(username).await;
    let user = Uuid::parse_str(&id).unwrap();
    sqlx::query("INSERT INTO user_lifetime_counters (user_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(user)
        .execute(&app.pool)
        .await
        .unwrap();
    (token, user)
}

/// Puts the cutover `days_ago` UTC days back.
async fn cutover(pool: &sqlx::PgPool, days_ago: i32) {
    sqlx::query("UPDATE user_activity_cutover SET day = (now() AT TIME ZONE 'UTC')::date - $1")
        .bind(days_ago)
        .execute(pool)
        .await
        .unwrap();
}

/// A bucket `hours_ago` with `swipes` right swipes, all of them adds.
async fn seed_bucket(pool: &sqlx::PgPool, user: Uuid, hours_ago: i32, swipes: i64) {
    sqlx::query(
        "INSERT INTO user_activity_buckets (user_id, bucket, swipes_right, added)
         VALUES ($1, date_bin('15 minutes', now() - make_interval(hours => $2),
                              TIMESTAMPTZ '2000-01-01 00:00:00+00'), $3, $3)",
    )
    .bind(user)
    .bind(hours_ago)
    .bind(swipes)
    .execute(pool)
    .await
    .unwrap();
}

/// A UTC day `days_ago` with `swipes` right swipes, all of them adds.
async fn seed_day(pool: &sqlx::PgPool, user: Uuid, days_ago: i32, swipes: i64) {
    sqlx::query(
        "INSERT INTO user_daily_activity (user_id, day, swipes_right, added)
         VALUES ($1, (now() AT TIME ZONE 'UTC')::date - $2, $3, $3)",
    )
    .bind(user)
    .bind(days_ago)
    .bind(swipes)
    .execute(pool)
    .await
    .unwrap();
}

async fn get_in(app: &TestApp, path: &str, token: &str, zone: Option<&str>) -> Value {
    let headers: Vec<(HeaderName, String)> = zone
        .map(|zone| (HeaderName::from_static(TIME_ZONE_HEADER), zone.to_owned()))
        .into_iter()
        .collect();
    let (status, _, body) = app
        .send_raw(Method::GET, path, None, Some(token), &headers)
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

/// Home's days as (date, cards added).
fn added_by_day(home: &Value) -> Vec<(String, u64)> {
    home["week"]
        .as_array()
        .unwrap()
        .iter()
        .map(|day| {
            (
                day["day"].as_str().unwrap().to_owned(),
                day["outcomes"]["added"].as_u64().unwrap(),
            )
        })
        .collect()
}

/// Activity's days as (date, swipes).
fn swipes_by_day(activity: &Value) -> Vec<(String, u64)> {
    activity["days"]
        .as_array()
        .unwrap()
        .iter()
        .map(|day| {
            (
                day["day"].as_str().unwrap().to_owned(),
                day["swipes"].as_u64().unwrap(),
            )
        })
        .collect()
}

/// The date `hours_ago` in `zone`, by the database.
async fn date_in(pool: &sqlx::PgPool, zone: &str, hours_ago: i32) -> String {
    sqlx::query_scalar("SELECT ((now() - make_interval(hours => $2)) AT TIME ZONE $1)::date::text")
        .bind(zone)
        .bind(hours_ago)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn a_named_zone_reads_its_own_days(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, user) = account(&app, "zonedays").await;
    cutover(&pool, 30).await;
    seed_bucket(&pool, user, 0, 3).await;
    seed_bucket(&pool, user, 48, 2).await;

    // Fourteen hours ahead and eleven behind: never both on UTC's date.
    for zone in ["Pacific/Kiritimati", "Pacific/Pago_Pago"] {
        let today = date_in(&pool, zone, 0).await;
        let earlier = date_in(&pool, zone, 48).await;
        let want = vec![(earlier, 2), (today.clone(), 3)];

        let home = get_in(&app, HOME_ROUTE, &token, Some(zone)).await;
        assert_eq!(home["through"], json!(today), "{zone} {home}");
        assert_eq!(added_by_day(&home), want, "{zone} {home}");

        let activity = get_in(&app, ACTIVITY_ROUTE, &token, Some(zone)).await;
        assert_eq!(activity["through"], json!(today), "{zone} {activity}");
        assert_eq!(swipes_by_day(&activity), want, "{zone} {activity}");
    }
}

#[sqlx::test]
async fn no_zone_and_a_bogus_one_read_utc_days_from_the_day_table(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, user) = account(&app, "nozone").await;
    cutover(&pool, 30).await;
    seed_day(&pool, user, 0, 4).await;
    seed_bucket(&pool, user, 0, 9).await;
    let today = date_in(&pool, "UTC", 0).await;

    for zone in [None, Some("Not/AZone"), Some(""), Some("-08:00")] {
        let home = get_in(&app, HOME_ROUTE, &token, zone).await;
        assert_eq!(home["through"], json!(today), "{zone:?} {home}");
        assert_eq!(added_by_day(&home), [(today.clone(), 4)], "{zone:?}");
        let activity = get_in(&app, ACTIVITY_ROUTE, &token, zone).await;
        assert_eq!(swipes_by_day(&activity), [(today.clone(), 4)], "{zone:?}");
    }
}

#[sqlx::test]
async fn the_cutover_day_counts_once(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, user) = account(&app, "cutover").await;
    cutover(&pool, 0).await;
    // Yesterday is before the cutover: its day row counts and its bucket doesn't.
    seed_day(&pool, user, 1, 5).await;
    seed_bucket(&pool, user, 24, 5).await;
    let (status, body) = app
        .post(
            RECORD_USAGE_ROUTE,
            json!({ "swipes_right": 2, "swipes_left": 1, "swipes_up": 0, "swipes_down": 0,
                    "searches": 1, "signals": [], "select_signals": [] }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");

    let activity = get_in(&app, ACTIVITY_ROUTE, &token, Some("Etc/UTC")).await;
    let want = [
        (date_in(&pool, "UTC", 24).await, 5),
        (date_in(&pool, "UTC", 0).await, 3),
    ];
    assert_eq!(swipes_by_day(&activity), want, "{activity}");
}

#[sqlx::test]
async fn an_undo_across_midnight_takes_back_from_the_bucket_and_the_day(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, user) = account(&app, "bucketundo").await;
    let flush = async |right: u32, taken_back: Value| {
        let batch = json!({ "swipes_right": right, "swipes_left": 0, "swipes_up": 0,
                            "swipes_down": 0, "searches": 0, "signals": [],
                            "select_signals": [], "taken_back": taken_back });
        let (status, body) = app.post(RECORD_USAGE_ROUTE, batch, Some(&token)).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    };
    flush(3, json!({})).await;
    // The swipes counted before the day rolled over.
    for moved in [
        "UPDATE user_activity_buckets SET bucket = bucket - interval '1 day' WHERE user_id = $1",
        "UPDATE user_daily_activity SET day = day - 1 WHERE user_id = $1",
    ] {
        sqlx::query(moved).bind(user).execute(&pool).await.unwrap();
    }
    flush(0, json!({ "swipes_right": 2 })).await;

    let (buckets, days): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT sum(swipes_right)::int8 FROM user_activity_buckets WHERE user_id = $1),
                (SELECT sum(swipes_right)::int8 FROM user_daily_activity WHERE user_id = $1)",
    )
    .bind(user)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((buckets, days), (1, 1));
}

#[sqlx::test]
async fn the_prune_takes_buckets_past_their_retention(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (_, user) = account(&app, "oldbuckets").await;
    seed_bucket(&pool, user, (ACTIVITY_BUCKET_RETENTION_DAYS + 1) * 24, 1).await;
    seed_bucket(&pool, user, (ACTIVITY_BUCKET_RETENTION_DAYS - 1) * 24, 1).await;

    let pruned = Postgres::from_pool(pool.clone())
        .prune_activity_buckets(ACTIVITY_BUCKET_RETENTION_DAYS)
        .await
        .unwrap();
    assert_eq!(pruned, 1);
}

#[sqlx::test]
async fn the_browser_may_send_the_zone(pool: sqlx::PgPool) {
    let app = TestApp::new(pool);
    let (_, headers, _) = app
        .send_raw(
            Method::OPTIONS,
            HOME_ROUTE,
            None,
            None,
            &[
                (HeaderName::from_static("origin"), TEST_ORIGIN.to_owned()),
                (
                    HeaderName::from_static("access-control-request-method"),
                    "GET".to_owned(),
                ),
                (
                    HeaderName::from_static("access-control-request-headers"),
                    TIME_ZONE_HEADER.to_owned(),
                ),
            ],
        )
        .await;
    let allowed = headers["access-control-allow-headers"].to_str().unwrap();
    assert!(allowed.contains(TIME_ZONE_HEADER), "{allowed}");
}
