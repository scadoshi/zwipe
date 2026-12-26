//! Some names belong to two different cards. An import line with one of those names
//! lands the same card every time: the one from a normal set before a playtest or
//! Un-set card, then the one legal in the most formats. A line that names a set and
//! number lands that printing, whichever card it belongs to.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    reason = "a test: helpers unwrap, and a panic is the failure report"
)]

mod common;

use axum::http::StatusCode;
use common::{CardFixture, TestApp, card, seed_cards};
use serde_json::json;
use uuid::Uuid;
use zwipe::domain::deck::models::deck::import_archidekt::{ArchidektCard, ArchidektDeck};
use zwipe::domain::deck::ports::DeckService;
use zwipe::domain::deck::services::Service;
use zwipe::outbound::sqlx::postgres::Postgres;
use zwipe_core::domain::deck::{Board, ImportMode};
use zwipe_core::http::paths::import_deck_cards_route;

/// The printings `text` lands in an empty deck, sorted.
async fn landed(app: &TestApp, pool: &sqlx::PgPool, username: &str, text: &str) -> Vec<Uuid> {
    let (token, _) = app.register_verified(username).await;
    let deck_id = app.create_deck(&token, "Shared Names", "commander").await;
    let (status, body) = app
        .post(
            &import_deck_cards_route(deck_id),
            json!({ "text": text }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "import {text:?}: {body}");
    sqlx::query_scalar(
        "SELECT scryfall_data_id FROM deck_cards WHERE deck_id = $1 ORDER BY scryfall_data_id",
    )
    .bind(deck_id)
    .fetch_all(pool)
    .await
    .unwrap()
}

/// A card whose oracle id and printing id both sort by `n`.
fn numbered(name: &str, n: u128) -> CardFixture {
    card(name).with_ids(Uuid::from_u128(0xa000 | n), Some(Uuid::from_u128(n)))
}

/// Two names, each shared by a normal card and a playtest card, seeded and numbered in
/// opposite orders so a tie falls on the wrong card for one of them. Returns
/// `[normal, playtest]` per name.
async fn seed_both_orders(pool: &sqlx::PgPool, names: [&str; 2]) -> [[CardFixture; 2]; 2] {
    let normal = |name: &str, n| {
        numbered(name, n)
            .set("mkm", "Murders at Karlov Manor")
            .collector_number(&n.to_string())
            .commander_legal()
    };
    let playtest = |name: &str, n| {
        numbered(name, n)
            .set("cmb2", "Mystery Booster 2")
            .collector_number(&n.to_string())
            .set_type("funny")
    };
    let first = [normal(names[0], 1), playtest(names[0], 2)];
    let second = [normal(names[1], 4), playtest(names[1], 3)];
    seed_cards(
        pool,
        &[
            first[0].clone(),
            first[1].clone(),
            second[1].clone(),
            second[0].clone(),
        ],
    )
    .await;
    [first, second]
}

#[sqlx::test]
async fn a_shared_name_lands_the_normal_card_before_the_playtest_one(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let [herring, poison] = seed_both_orders(&pool, ["Red Herring", "Pick Your Poison"]).await;

    assert_eq!(
        landed(&app, &pool, "bareline", "1 Red Herring\n1 Pick Your Poison").await,
        [herring[0].id(), poison[0].id()]
    );
}

#[sqlx::test]
async fn a_shared_front_face_lands_the_normal_card_too(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let [fast, wear] = seed_both_orders(&pool, ["Fast // Furious", "Wear // Tear"]).await;

    for (username, text) in [
        ("front", "1 Fast\n1 Wear"),
        ("full", "1 Fast // Furious\n1 Wear // Tear"),
    ] {
        assert_eq!(
            landed(&app, &pool, username, text).await,
            [fast[0].id(), wear[0].id()],
            "{text:?}"
        );
    }
}

#[sqlx::test]
async fn a_named_printing_lands_whichever_card_it_belongs_to(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let [herring, poison] = seed_both_orders(&pool, ["Red Herring", "Pick Your Poison"]).await;

    assert_eq!(
        landed(
            &app,
            &pool,
            "playtest",
            "1 Red Herring (CMB2) 2\n1 Pick Your Poison (CMB2) 3"
        )
        .await,
        [herring[1].id(), poison[1].id()]
    );
    assert_eq!(
        landed(
            &app,
            &pool,
            "normal",
            "1 Red Herring (MKM) 1\n1 Pick Your Poison (MKM) 4"
        )
        .await,
        [herring[0].id(), poison[0].id()]
    );
}

#[sqlx::test]
async fn a_number_picks_between_two_cards_of_one_set(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let spies = ["67a", "67b", "67c"].map(|number| {
        card("Sly Spy")
            .set("ust", "Unstable")
            .set_type("funny")
            .collector_number(number)
    });
    seed_cards(&pool, &spies).await;

    for (spy, number) in spies.iter().zip(["67a", "67b", "67c"]) {
        assert_eq!(
            landed(
                &app,
                &pool,
                &format!("spy{number}"),
                &format!("1 Sly Spy (UST) {number}")
            )
            .await,
            [spy.id()],
            "{number}"
        );
    }
}

#[sqlx::test]
async fn cards_of_one_name_go_by_legality_then_by_id(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let narrow = numbered("Armory", 1).legal("vintage");
    let wide = numbered("Armory", 2).legal("vintage").legal("modern");
    let high = numbered("Bastion", 4);
    let low = numbered("Bastion", 3);
    seed_cards(&pool, &[narrow, wide.clone(), high, low.clone()]).await;

    assert_eq!(
        landed(&app, &pool, "legality", "1 Armory\n1 Bastion").await,
        [wide.id(), low.id()]
    );
}

#[sqlx::test]
async fn an_archidekt_name_lands_the_normal_card(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let [herring, poison] = seed_both_orders(&pool, ["Red Herring", "Pick Your Poison"]).await;
    let (token, user_id) = app.register_verified("deckmover").await;
    let deck_id = app.create_deck(&token, "Shared Names", "commander").await;
    // An id the catalog doesn't hold sends the card to the name lookup.
    let cards = ["Red Herring", "Pick Your Poison"].map(|name| ArchidektCard {
        scryfall_id: Uuid::new_v4(),
        name: name.to_owned(),
        quantity: 1,
        finish: None,
    });

    let db = Postgres::from_pool(pool.clone());
    Service::new(db.clone(), db)
        .import_archidekt_deck(
            user_id.parse().unwrap(),
            deck_id,
            &ArchidektDeck {
                cards: cards.to_vec(),
                format: None,
                commanders: vec![],
            },
            Board::Deck,
            true,
            ImportMode::Add,
        )
        .await
        .unwrap();

    let rows: Vec<Uuid> = sqlx::query_scalar(
        "SELECT scryfall_data_id FROM deck_cards WHERE deck_id = $1 ORDER BY scryfall_data_id",
    )
    .bind(deck_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(rows, [herring[0].id(), poison[0].id()]);
}
