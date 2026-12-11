//! Home's own data: this and last week's swipe outcomes per day, the card on
//! the most of the user's mainboards and the deck card they added last.

#![expect(
    clippy::unwrap_used,
    reason = "a test: helpers outside #[test] fns unwrap, and a panic is the failure report"
)]

mod common;

use axum::http::StatusCode;
use common::{TestApp, card, seed_cards};
use serde_json::{Value, json};
use uuid::Uuid;
use zwipe_core::http::paths::{COMMANDER_SUGGESTIONS_ROUTE, HOME_ROUTE, RECORD_USAGE_ROUTE};

/// A printing and its card: (scryfall id, oracle id).
type Printing = (Uuid, Uuid);

/// Puts `printing` on `board` of `deck`, added `minutes_ago`.
async fn add_card(
    pool: &sqlx::PgPool,
    deck: Uuid,
    printing: Printing,
    board: &str,
    minutes_ago: i32,
) {
    sqlx::query(
        "INSERT INTO deck_cards (deck_id, scryfall_data_id, oracle_id, quantity, board, created_at)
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

/// Marks `deck` as last changed `minutes_ago`.
async fn set_updated_at(pool: &sqlx::PgPool, deck: Uuid, minutes_ago: i32) {
    sqlx::query("UPDATE decks SET updated_at = now() - make_interval(mins => $2) WHERE id = $1")
        .bind(deck)
        .bind(minutes_ago)
        .execute(pool)
        .await
        .unwrap();
}

/// Writes one day of outcomes `days_from_monday` days after this week's UTC
/// Monday, negative for the days before it.
async fn seed_day(
    pool: &sqlx::PgPool,
    user: Uuid,
    days_from_monday: i32,
    [added, skipped, maybed, removed]: [i64; 4],
) {
    sqlx::query(
        "INSERT INTO user_daily_activity (user_id, day, swipes_left, added, skipped, maybed, removed)
         VALUES ($1, date_trunc('week', (now() AT TIME ZONE 'UTC'))::date + $2, 1, $3, $4, $5, $6)",
    )
    .bind(user)
    .bind(days_from_monday)
    .bind(added)
    .bind(skipped)
    .bind(maybed)
    .bind(removed)
    .execute(pool)
    .await
    .unwrap();
}

/// The database's UTC Monday of this week plus `days`, as the wire writes a date.
async fn monday_plus(pool: &sqlx::PgPool, days: i32) -> String {
    sqlx::query_scalar("SELECT (date_trunc('week', (now() AT TIME ZONE 'UTC'))::date + $1)::text")
        .bind(days)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn home(app: &TestApp, token: &str) -> Value {
    let (status, body) = app.get(HOME_ROUTE, Some(token)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

#[sqlx::test]
async fn home_needs_a_session(pool: sqlx::PgPool) {
    let app = TestApp::new(pool);
    let (status, _) = app.get(HOME_ROUTE, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn a_new_account_has_an_empty_home(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, _) = app.register_verified("quiethome").await;

    let body = home(&app, &token).await;
    let today: String = sqlx::query_scalar("SELECT ((now() AT TIME ZONE 'UTC')::date)::text")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(body["through"], json!(today), "{body}");
    assert_eq!(body["week"], json!([]), "{body}");
    assert_eq!(body["most_used"], Value::Null, "{body}");
    assert_eq!(body["last_added"], Value::Null, "{body}");
}

#[sqlx::test]
async fn the_week_holds_this_week_and_the_last_by_outcome(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, uid) = app.register_verified("weekly").await;
    let user = Uuid::parse_str(&uid).unwrap();

    // This week's Monday, last week's Monday and Sunday, and the Sunday
    // before last week, which is too old.
    seed_day(&pool, user, 0, [4, 9, 2, 1]).await;
    seed_day(&pool, user, -7, [1, 0, 0, 0]).await;
    seed_day(&pool, user, -1, [0, 3, 0, 0]).await;
    seed_day(&pool, user, -8, [5, 5, 5, 5]).await;
    // Swipes with no outcome are no day of the chart's.
    seed_day(&pool, user, -6, [0, 0, 0, 0]).await;
    // Another account's day stays its own.
    let (_, other) = app.register_verified("otherweek").await;
    seed_day(&pool, Uuid::parse_str(&other).unwrap(), 0, [7, 7, 7, 7]).await;

    let body = home(&app, &token).await;
    let days: Vec<(String, [u64; 4])> = body["week"]
        .as_array()
        .unwrap()
        .iter()
        .map(|day| {
            let outcomes = &day["outcomes"];
            (
                day["day"].as_str().unwrap().to_string(),
                ["added", "skipped", "maybed", "removed"]
                    .map(|outcome| outcomes[outcome].as_u64().unwrap()),
            )
        })
        .collect();
    assert_eq!(
        days,
        vec![
            (monday_plus(&pool, -7).await, [1, 0, 0, 0]),
            (monday_plus(&pool, -1).await, [0, 3, 0, 0]),
            (monday_plus(&pool, 0).await, [4, 9, 2, 1]),
        ],
        "oldest first, two weeks back from Monday, empty days left out: {body}"
    );
}

#[sqlx::test]
async fn a_usage_flush_shows_in_todays_outcomes(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, uid) = app.register_verified("flusher").await;
    let user = Uuid::parse_str(&uid).unwrap();
    let bolt = card("Lightning Bolt");
    let bolt_oracle = bolt.oracle_id().unwrap();
    seed_cards(&pool, &[bolt]).await;
    let deck = app.create_deck(&token, "Burn", "modern").await;
    // Registration starts the lifetime row in the background; the flush
    // needs it there first.
    sqlx::query("INSERT INTO user_lifetime_counters (user_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();

    let (status, reply) = app
        .post(
            RECORD_USAGE_ROUTE,
            json!({
                "swipes_right": 2, "swipes_left": 1, "swipes_up": 1, "swipes_down": 0,
                "searches": 0,
                "signals": [{
                    "card_oracle_id": bolt_oracle, "deck_id": deck,
                    "shown": 4, "added": 2, "skipped": 1, "maybed": 1, "removed": 1
                }]
            }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "usage flush: {reply}");

    let body = home(&app, &token).await;
    let week = body["week"].as_array().unwrap();
    assert_eq!(week.len(), 1, "{body}");
    let today = week.first().unwrap();
    assert_eq!(today["day"], body["through"], "{body}");
    assert_eq!(
        today["outcomes"],
        json!({ "added": 2, "skipped": 1, "maybed": 1, "removed": 1 }),
        "{body}"
    );
}

#[sqlx::test]
async fn the_most_used_card_is_on_the_most_mainboards(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, _) = app.register_verified("mostusedowner").await;

    let ring_old = card("Sol Ring").type_line("Artifact");
    let ring_oracle = ring_old.oracle_id().unwrap();
    let ring_new = card("Sol Ring")
        .type_line("Artifact")
        .oracle(Some(ring_oracle));
    let signet = card("Arcane Signet").type_line("Artifact");
    let forest = card("Forest").mono("G").type_line("Basic Land — Forest");
    let side = card("Always Sideboard").type_line("Instant");
    let old = (ring_old.id(), ring_oracle);
    let new = (ring_new.id(), ring_oracle);
    let sig = (signet.id(), signet.oracle_id().unwrap());
    let basic = (forest.id(), forest.oracle_id().unwrap());
    let sideboard = (side.id(), side.oracle_id().unwrap());
    seed_cards(&pool, &[ring_old, ring_new, signet, forest, side]).await;

    let one = app.create_deck(&token, "One", "standard").await;
    let two = app.create_deck(&token, "Two", "pioneer").await;
    let three = app.create_deck(&token, "Three", "modern").await;
    // A deck with no mainboard card is not one of the decks counted.
    let empty = app.create_deck(&token, "Sideboard Only", "modern").await;
    for (deck, ring) in [(one, old), (two, old), (three, new)] {
        add_card(&pool, deck, ring, "deck", 60).await;
        add_card(&pool, deck, basic, "deck", 60).await;
        add_card(&pool, deck, sideboard, "sideboard", 60).await;
    }
    add_card(&pool, one, sig, "deck", 60).await;
    add_card(&pool, two, sig, "deck", 60).await;
    add_card(&pool, empty, sideboard, "sideboard", 60).await;
    set_updated_at(&pool, one, 30).await;
    set_updated_at(&pool, two, 20).await;
    set_updated_at(&pool, three, 10).await;
    set_updated_at(&pool, empty, 5).await;

    let body = home(&app, &token).await;
    let most_used = &body["most_used"];
    assert_eq!(
        most_used["card"]["scryfall_data"]["name"], "Sol Ring",
        "{body}"
    );
    assert_eq!(
        most_used["card"]["scryfall_data"]["id"],
        json!(new.0),
        "the printing in the most recently updated deck: {body}"
    );
    assert_eq!(
        most_used["decks"], 3,
        "basics and sideboards never win: {body}"
    );
    assert_eq!(
        most_used["of_decks"], 3,
        "decks with a mainboard card: {body}"
    );

    let (status, suggestions) = app.get(COMMANDER_SUGGESTIONS_ROUTE, Some(&token)).await;
    assert_eq!(status, StatusCode::OK, "{suggestions}");
    let staple = &suggestions["profile"]["staples"][0];
    assert_eq!(
        (
            &most_used["card"]["scryfall_data"]["id"],
            &most_used["decks"]
        ),
        (&staple["card"]["scryfall_data"]["id"], &staple["decks"]),
        "Home's card is Playstyle's first staple: {suggestions}"
    );
}

#[sqlx::test]
async fn no_card_in_two_decks_means_no_most_used_card(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, _) = app.register_verified("onedeck").await;
    let ring = card("Sol Ring").type_line("Artifact");
    let signet = card("Arcane Signet").type_line("Artifact");
    let r = (ring.id(), ring.oracle_id().unwrap());
    let s = (signet.id(), signet.oracle_id().unwrap());
    seed_cards(&pool, &[ring, signet]).await;
    let one = app.create_deck(&token, "One", "standard").await;
    let two = app.create_deck(&token, "Two", "standard").await;
    add_card(&pool, one, r, "deck", 60).await;
    add_card(&pool, two, s, "deck", 60).await;

    let body = home(&app, &token).await;
    assert_eq!(body["most_used"], Value::Null, "{body}");
    assert!(body["last_added"].is_object(), "{body}");
}

#[sqlx::test]
async fn last_added_is_the_newest_deck_card_with_its_deck(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, _) = app.register_verified("adder").await;
    let (other_token, _) = app.register_verified("otheradder").await;

    let ring = card("Sol Ring").type_line("Artifact");
    let signet = card("Arcane Signet").type_line("Artifact");
    let maybe = card("Maybe Later").type_line("Sorcery");
    let theirs = card("Someone Else's").type_line("Creature");
    let r = (ring.id(), ring.oracle_id().unwrap());
    let s = (signet.id(), signet.oracle_id().unwrap());
    let m = (maybe.id(), maybe.oracle_id().unwrap());
    let t = (theirs.id(), theirs.oracle_id().unwrap());
    seed_cards(&pool, &[ring, signet, maybe, theirs]).await;

    let old_deck = app.create_deck(&token, "Old Deck", "standard").await;
    let new_deck = app.create_deck(&token, "New Deck", "modern").await;
    let other_deck = app.create_deck(&other_token, "Not Mine", "modern").await;
    add_card(&pool, old_deck, r, "deck", 90).await;
    add_card(&pool, new_deck, s, "deck", 30).await;
    add_card(&pool, other_deck, t, "deck", 1).await;

    let body = home(&app, &token).await;
    let last = &body["last_added"];
    assert_eq!(last["card"]["scryfall_data"]["id"], json!(s.0), "{body}");
    assert_eq!(last["deck_id"], json!(new_deck), "{body}");
    assert_eq!(last["deck_name"], "New Deck", "{body}");
    assert!(last["added_at"].is_string(), "{body}");

    // A change to an older card is not an add.
    sqlx::query(
        "UPDATE deck_cards SET quantity = 3, board = 'sideboard', updated_at = now()
         WHERE deck_id = $1 AND oracle_id = $2",
    )
    .bind(old_deck)
    .bind(r.1)
    .execute(&pool)
    .await
    .unwrap();
    let body = home(&app, &token).await;
    assert_eq!(
        body["last_added"]["card"]["scryfall_data"]["id"],
        json!(s.0),
        "{body}"
    );

    // A maybeboard card is an add as any other.
    add_card(&pool, old_deck, m, "maybeboard", 5).await;
    let body = home(&app, &token).await;
    let last = &body["last_added"];
    assert_eq!(last["card"]["scryfall_data"]["id"], json!(m.0), "{body}");
    assert_eq!(last["deck_name"], "Old Deck", "{body}");
}
