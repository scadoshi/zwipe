//! Home's one personal read: the lifetime counters, the play style, this
//! week's swipes against last week's, and the hand's cards.

#![expect(
    clippy::unwrap_used,
    reason = "a test: helpers outside #[test] fns unwrap, and a panic is the failure report"
)]

mod common;

use axum::http::StatusCode;
use common::{TestApp, card, seed_cards};
use serde_json::{Value, json};
use uuid::Uuid;
use zwipe_core::http::paths::{
    GET_MY_METRICS_ROUTE, HOME_ROUTE, PLAYSTYLE_ROUTE, add_commander_maybeboard_card_route,
};

/// Writes one day of swipes `days_ago` UTC days back.
async fn seed_day(
    pool: &sqlx::PgPool,
    user: Uuid,
    days_ago: i32,
    (right, up, left): (i32, i32, i32),
) {
    sqlx::query(
        "INSERT INTO user_daily_activity (user_id, day, swipes_right, swipes_up, swipes_left, swipes_down)
         VALUES ($1, (now() AT TIME ZONE 'UTC')::date - $2, $3, $4, $5, 40)",
    )
    .bind(user)
    .bind(days_ago)
    .bind(right)
    .bind(up)
    .bind(left)
    .execute(pool)
    .await
    .unwrap();
}

/// Puts `printing` on `board` of `deck`, added `minutes_ago` minutes ago.
async fn put(
    pool: &sqlx::PgPool,
    deck: Uuid,
    printing: (Uuid, Uuid),
    board: &str,
    minutes_ago: i32,
) {
    sqlx::query(
        "INSERT INTO deck_cards (deck_id, scryfall_data_id, oracle_id, quantity, board, created_at) \
         VALUES ($1, $2, $3, 1, $4, now() - make_interval(mins => $5))",
    )
    .bind(deck)
    .bind(printing.0)
    .bind(printing.1)
    .bind(board)
    .bind(minutes_ago)
    .execute(pool)
    .await
    .unwrap();
}

/// Lists a set released `days_ago` days back (negative: still to come).
async fn seed_set(pool: &sqlx::PgPool, code: &str, set_type: &str, days_ago: i32, cards: i32) {
    sqlx::query(
        "INSERT INTO sets (code, scryfall_id, name, set_type, released_at, card_count, icon_svg_uri)
         VALUES ($1, $2, upper($1), $3, CURRENT_DATE - $4, $5, '')",
    )
    .bind(code)
    .bind(Uuid::new_v4())
    .bind(set_type)
    .bind(days_ago)
    .bind(cards)
    .execute(pool)
    .await
    .unwrap();
}

fn name(card: &Value) -> &str {
    card["scryfall_data"]["name"].as_str().unwrap()
}

#[sqlx::test]
async fn home_needs_a_session(pool: sqlx::PgPool) {
    let app = TestApp::new(pool);
    let (status, _) = app.get(HOME_ROUTE, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn a_new_account_reads_zeros_a_blank_week_and_an_empty_hand(pool: sqlx::PgPool) {
    let app = TestApp::new(pool);
    let (token, _) = app.register_verified("newcomer").await;

    let (status, body) = app.get(HOME_ROUTE, Some(&token)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["counts"]["swipes_right"], 0, "{body}");
    assert_eq!(body["play_style"]["deck_count"], 0, "{body}");

    let days = body["week"]["days"].as_array().unwrap();
    assert_eq!(days.len(), 7, "{body}");
    assert!(
        days.iter()
            .all(|d| d["added"] == 0 && d["maybed"] == 0 && d["skipped"] == 0),
        "{body}"
    );
    assert_eq!(days[0]["day"], body["week"]["monday"], "{body}");
    assert_eq!(
        body["week"]["last_week"],
        json!({ "added": 0, "maybed": 0, "skipped": 0 }),
        "{body}"
    );
    assert_eq!(
        body["hand"],
        json!({ "pet": null, "last_added": null, "maybeboard_newest": null, "newest_set": null }),
        "{body}"
    );
}

#[sqlx::test]
async fn home_reads_the_week_the_counters_and_the_play_style(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, uid) = app.register_verified("weekly").await;
    let user = Uuid::parse_str(&uid).unwrap();

    seed_day(&pool, user, 0, (3, 1, 2)).await;
    // The same weekday last week counts toward its totals; two weeks back
    // and a day dated after today do not.
    seed_day(&pool, user, 7, (5, 0, 4)).await;
    seed_day(&pool, user, 14, (90, 90, 90)).await;
    seed_day(&pool, user, -1, (70, 70, 70)).await;

    let (status, body) = app.get(HOME_ROUTE, Some(&token)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let week = &body["week"];
    let days = week["days"].as_array().unwrap();
    let today: Vec<&Value> = days
        .iter()
        .filter(|d| d["day"] == week["through"])
        .collect();
    assert_eq!(today.len(), 1, "today is in this week: {body}");
    assert_eq!(
        (
            today[0]["added"].clone(),
            today[0]["maybed"].clone(),
            today[0]["skipped"].clone()
        ),
        (json!(3), json!(1), json!(2)),
        "right adds, up saves, left skips, down is not counted: {body}"
    );
    let rest: u64 = days
        .iter()
        .filter(|d| d["day"] != week["through"])
        .map(|d| {
            d["added"].as_u64().unwrap()
                + d["maybed"].as_u64().unwrap()
                + d["skipped"].as_u64().unwrap()
        })
        .sum();
    assert_eq!(rest, 0, "no other day of this week has swipes: {body}");
    assert_eq!(
        week["last_week"],
        json!({ "added": 5, "maybed": 0, "skipped": 4 }),
        "{body}"
    );

    // A user with no counters row reads zeros stamped at read time, so the
    // two reads differ only in `updated_at`.
    let (_, mut metrics) = app.get(GET_MY_METRICS_ROUTE, Some(&token)).await;
    let mut counts = body["counts"].clone();
    for read in [&mut metrics, &mut counts] {
        read.as_object_mut().unwrap().remove("updated_at");
    }
    assert_eq!(counts, metrics, "the counters are /metrics' own");
    let (_, play_style) = app.get(PLAYSTYLE_ROUTE, Some(&token)).await;
    assert_eq!(
        body["play_style"], play_style,
        "the play style is /playstyle's own"
    );
}

#[sqlx::test]
async fn the_hand_holds_the_pet_the_last_added_the_newest_save_and_the_newest_set(
    pool: sqlx::PgPool,
) {
    let app = TestApp::new(pool.clone());
    let (token, _) = app.register_verified("collector").await;

    let staple = card("Shared Staple");
    let forest = card("Forest").type_line("Basic Land");
    let side = card("Sideboard Regular");
    let fresh = card("Freshly Added");
    let first_save = card("Older Save").mono("R").commander_legal();
    let newest_save = card("Newer Save").mono("G").commander_legal();
    let cheap = card("Cheap Common").set("nws", "NWS").usd("0.10");
    let pricey = card("Pricey Rare").set("nws", "NWS").usd("12.00");
    let promo = card("Promo Pricier")
        .set("nws", "NWS")
        .usd("99.00")
        .promo(true);
    let older = card("Older Set Card").set("old", "OLD").usd("50.00");
    let upcoming = card("Spoiled Card").set("fut", "FUT").usd("80.00");
    let printing = |c: &common::CardFixture| (c.id(), c.oracle_id().unwrap());
    let (staple_p, forest_p, side_p, fresh_p) = (
        printing(&staple),
        printing(&forest),
        printing(&side),
        printing(&fresh),
    );
    let (first_oracle, newest_oracle) = (
        first_save.oracle_id().unwrap(),
        newest_save.oracle_id().unwrap(),
    );
    seed_cards(
        &pool,
        &[
            staple,
            forest,
            side,
            fresh,
            first_save,
            newest_save,
            cheap,
            pricey,
            promo,
            older,
            upcoming,
        ],
    )
    .await;

    // The basic is on every deck and the sideboard card on every sideboard;
    // the staple is the mainboard card on the most decks.
    let decks = [
        app.create_deck(&token, "One", "commander").await,
        app.create_deck(&token, "Two", "commander").await,
        app.create_deck(&token, "Three", "commander").await,
    ];
    for deck in decks {
        put(&pool, deck, forest_p, "deck", 30).await;
        put(&pool, deck, side_p, "sideboard", 1).await;
    }
    put(&pool, decks[0], staple_p, "deck", 20).await;
    put(&pool, decks[1], staple_p, "deck", 20).await;
    put(&pool, decks[2], fresh_p, "deck", 5).await;

    for oracle in [first_oracle, newest_oracle] {
        let (status, body) = app
            .post(
                &add_commander_maybeboard_card_route(oracle),
                json!({}),
                Some(&token),
            )
            .await;
        assert_eq!(status, StatusCode::NO_CONTENT, "save: {body}");
    }

    // The newest main set released so far; a newer promo set and a set
    // still to come are passed over.
    seed_set(&pool, "old", "expansion", 90, 1).await;
    seed_set(&pool, "nws", "expansion", 3, 3).await;
    seed_set(&pool, "prm", "promo", 1, 1).await;
    seed_set(&pool, "fut", "core", -10, 1).await;

    let (status, body) = app.get(HOME_ROUTE, Some(&token)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let hand = &body["hand"];
    assert_eq!(name(&hand["pet"]["card"]), "Shared Staple", "{body}");
    assert_eq!(hand["pet"]["decks"], 2, "{body}");
    assert_eq!(name(&hand["last_added"]["card"]), "Freshly Added", "{body}");
    assert_eq!(hand["last_added"]["deck_id"], json!(decks[2]), "{body}");
    assert_eq!(name(&hand["maybeboard_newest"]), "Newer Save", "{body}");
    assert_eq!(hand["newest_set"]["code"], "nws", "{body}");
    assert_eq!(hand["newest_set"]["name"], "NWS", "{body}");
    assert_eq!(
        name(&hand["newest_set"]["card"]),
        "Pricey Rare",
        "the priciest card that is not a promo: {body}"
    );
}
