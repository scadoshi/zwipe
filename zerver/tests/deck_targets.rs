//! The card role targets on a deck through the real router: saving, clearing and copying them, and
//! what they and today's swipes do to the deck's swipe pile.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a test: helpers outside #[test] fns unwrap and index, and a panic is the failure report"
)]

mod common;

use axum::http::{HeaderName, Method, StatusCode};
use common::{TestApp, card, seed_cards};
use serde_json::{Value, json};
use uuid::Uuid;
use zwipe_core::http::endpoint::TIME_ZONE_HEADER;
use zwipe_core::http::paths::{
    DECK_ROUTE, clone_deck_route, deck_profile_route, deck_route, search_deck_cards_route,
};

const TARGETS: [&str; 4] = [
    "ramp_target",
    "draw_target",
    "removal_target",
    "wipe_target",
];

/// The four targets of a deck reply, null where the reply leaves one out.
fn targets(deck: &Value) -> [Value; 4] {
    TARGETS.map(|field| deck.get(field).cloned().unwrap_or(Value::Null))
}

#[sqlx::test]
async fn targets_save_clear_and_survive_an_older_client(pool: sqlx::PgPool) {
    let app = TestApp::new(pool);
    let (token, _) = app.register_verified("targets").await;
    let (status, deck) = app
        .post(
            DECK_ROUTE,
            json!({
                "name": "Targets", "format": "commander",
                "ramp_target": 12, "draw_target": 9, "removal_target": 0, "wipe_target": 2,
            }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "create: {deck}");
    assert_eq!(targets(&deck), [json!(12), json!(9), json!(0), json!(2)]);
    let id: Uuid = deck["id"].as_str().unwrap().parse().unwrap();

    // An older client names only the fields it knows.
    let (status, deck) = app
        .patch(
            &deck_route(id),
            json!({ "name": "Renamed", "land_target": 36 }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "older client: {deck}");
    assert_eq!(
        targets(&deck),
        [json!(12), json!(9), json!(0), json!(2)],
        "a field left out is left alone"
    );

    // Null clears one, and a number sets one.
    let (status, _) = app
        .patch(
            &deck_route(id),
            json!({ "ramp_target": null, "wipe_target": 4 }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, deck) = app.get(&deck_profile_route(id), Some(&token)).await;
    assert_eq!(status, StatusCode::OK, "profile: {deck}");
    assert_eq!(targets(&deck), [Value::Null, json!(9), json!(0), json!(4)]);
    let (status, decks) = app.get(DECK_ROUTE, Some(&token)).await;
    assert_eq!(status, StatusCode::OK, "list: {decks}");
    assert_eq!(targets(&decks[0]), targets(&deck), "the list agrees");

    for bad in [-1, 101] {
        for field in TARGETS {
            let (status, body) = app
                .patch(&deck_route(id), json!({ field: bad }), Some(&token))
                .await;
            assert_eq!(
                status,
                StatusCode::UNPROCESSABLE_ENTITY,
                "{field} {bad}: {body}"
            );
        }
    }

    let (status, copy) = app
        .post(
            &clone_deck_route(id),
            json!({ "new_name": "Copy" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "copy: {copy}");
    let copy_id: Uuid = copy["deck_id"].as_str().unwrap().parse().unwrap();
    let (_, copy) = app.get(&deck_profile_route(copy_id), Some(&token)).await;
    assert_eq!(targets(&copy), targets(&deck), "a copy keeps the targets");
}

/// A Commander deck whose commander has synergy data naming only itself, so every other card is
/// unscored and the lifts alone order the pile. Returns the token and the deck.
async fn synergy_deck(
    app: &TestApp,
    pool: &sqlx::PgPool,
    commander: (Uuid, Uuid),
) -> (String, Uuid) {
    let (token, _) = app.register_verified("lifter").await;
    let payload = json!({
        "lists": [{ "tag": "hi", "cards": [{ "name": "Lift Commander", "synergy": 0.9 }] }]
    });
    sqlx::query(
        "INSERT INTO commander_synergy (oracle_id, commander_name, payload) VALUES ($1, 'Lift Commander', $2)",
    )
    .bind(commander.1)
    .bind(sqlx::types::Json(&payload))
    .execute(pool)
    .await
    .unwrap();
    let deck = app.create_deck(&token, "Lifts", "commander").await;
    let (status, body) = app
        .patch(
            &deck_route(deck),
            json!({ "commander_id": commander.0 }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "commander: {body}");
    (token, deck)
}

/// How many of the first page's names start with `prefix`, asked from `zone`.
async fn on_first_page(app: &TestApp, token: &str, deck: Uuid, zone: &str, prefix: &str) -> usize {
    let (status, _, body) = app
        .send_raw(
            Method::POST,
            &search_deck_cards_route(deck),
            Some(json!({})),
            Some(token),
            &[(HeaderName::from_static(TIME_ZONE_HEADER), zone.to_owned())],
        )
        .await;
    assert_eq!(status, StatusCode::OK, "serve: {body}");
    body["cards"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| {
            c["scryfall_data"]["name"]
                .as_str()
                .unwrap()
                .starts_with(prefix)
        })
        .count()
}

/// A half full deck with no wipes serves wipes on its first page, and a target of 0 stops that.
/// Four wipes sort last by name behind 60 plain cards, so only the lift brings them forward. A page
/// holds 24 of its hand of 25 and leaves one for the deep pool, so one of the four may miss it.
#[sqlx::test]
async fn a_short_deck_serves_what_it_lacks_until_the_target_is_zero(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let commander = card("Lift Commander")
        .type_line("Legendary Creature \u{2014} Human")
        .commander_legal();
    let commander_ids = (commander.id(), commander.oracle_id().unwrap());
    let filler = card("Held Forest").type_line("Basic Land");
    let filler_ids = (filler.id(), filler.oracle_id().unwrap());
    let mut fixtures = vec![commander, filler];
    fixtures.extend((1..=60).map(|i| card(&format!("Aaa{i:02}"))));
    fixtures.extend((1..=4).map(|i| card(&format!("Zzz{i:02}")).categories(&["wipe"])));
    seed_cards(&pool, &fixtures).await;
    let (token, deck) = synergy_deck(&app, &pool, commander_ids).await;
    let zone = "UTC";

    assert_eq!(
        on_first_page(&app, &token, deck, zone, "Zzz").await,
        0,
        "an empty deck is short on nothing"
    );

    sqlx::query(
        "INSERT INTO deck_cards (deck_id, scryfall_data_id, oracle_id, quantity) VALUES ($1, $2, $3, 50)",
    )
    .bind(deck)
    .bind(filler_ids.0)
    .bind(filler_ids.1)
    .execute(&pool)
    .await
    .unwrap();
    assert!(on_first_page(&app, &token, deck, zone, "Zzz").await >= 3);

    let (status, _) = app
        .patch(&deck_route(deck), json!({ "wipe_target": 0 }), Some(&token))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(on_first_page(&app, &token, deck, zone, "Zzz").await, 0);
}

/// Adding one kind and skipping another brings the first kind forward today, and yesterday's
/// swipes do nothing.
#[sqlx::test]
async fn todays_swipes_steer_the_pile_and_yesterdays_do_not(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let commander = card("Lift Commander")
        .type_line("Legendary Creature \u{2014} Human")
        .commander_legal();
    let commander_ids = (commander.id(), commander.oracle_id().unwrap());
    let added: Vec<_> = (1..=5)
        .map(|i| card(&format!("Kept{i}")).categories(&["mill"]))
        .collect();
    let skipped: Vec<_> = (1..=5)
        .map(|i| card(&format!("Passed{i}")).categories(&["burn"]))
        .collect();
    let added_ids: Vec<_> = added
        .iter()
        .map(|c| (c.id(), c.oracle_id().unwrap()))
        .collect();
    let skipped_ids: Vec<_> = skipped.iter().map(|c| c.oracle_id().unwrap()).collect();
    let mut fixtures = vec![commander];
    fixtures.extend(added);
    fixtures.extend(skipped);
    fixtures.extend((1..=60).map(|i| card(&format!("Aaa{i:02}"))));
    fixtures.extend((1..=4).map(|i| card(&format!("Zzz{i:02}")).categories(&["mill"])));
    seed_cards(&pool, &fixtures).await;
    let (token, deck) = synergy_deck(&app, &pool, commander_ids).await;

    for (n, ids) in (0i32..).zip(&added_ids) {
        sqlx::query(
            "INSERT INTO deck_cards (deck_id, scryfall_data_id, oracle_id, quantity, created_at)
             VALUES ($1, $2, $3, 1, now() - make_interval(secs => $4))",
        )
        .bind(deck)
        .bind(ids.0)
        .bind(ids.1)
        .bind(f64::from(n))
        .execute(&pool)
        .await
        .unwrap();
    }
    for oracle_id in &skipped_ids {
        sqlx::query(
            "INSERT INTO deck_card_suppressions (deck_id, oracle_id, source) VALUES ($1, $2, 'skip')",
        )
        .bind(deck)
        .bind(oracle_id)
        .execute(&pool)
        .await
        .unwrap();
    }
    assert!(on_first_page(&app, &token, deck, "UTC", "Zzz").await >= 3);

    for table in [
        "UPDATE deck_cards SET created_at = created_at - interval '25 hours'",
        "UPDATE deck_card_suppressions SET suppressed_at = suppressed_at - interval '25 hours'",
    ] {
        sqlx::query(table).execute(&pool).await.unwrap();
    }
    assert_eq!(
        on_first_page(&app, &token, deck, "UTC", "Zzz").await,
        0,
        "yesterday's swipes no longer steer"
    );
}
