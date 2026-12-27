//! An Archidekt card whose printing id isn't in the catalog lands the printing
//! a pasted list lands for the same name.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a test: helpers unwrap and index, and a panic is the failure report"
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
use zwipe_core::domain::card::models::card_finish::CardFinish;
use zwipe_core::domain::deck::{Board, Format, ImportMode};
use zwipe_core::http::paths::{DECK_ROUTE, import_deck_cards_route};

/// A card in an Archidekt deck, by the printing id Archidekt gives.
fn entry(scryfall_id: Uuid, name: &str, finish: Option<CardFinish>) -> ArchidektCard {
    ArchidektCard {
        scryfall_id,
        name: name.to_owned(),
        quantity: 1,
        finish,
    }
}

/// A new deck with no format, as `(token, user_id, deck_id)`.
async fn blank_deck(app: &TestApp, username: &str) -> (String, Uuid, Uuid) {
    let (token, user_id) = app.register_verified(username).await;
    let (status, deck) = app
        .post(DECK_ROUTE, json!({ "name": "Blank" }), Some(&token))
        .await;
    assert_eq!(status, StatusCode::CREATED, "deck create: {deck}");
    let deck_id = deck["id"].as_str().unwrap().parse().unwrap();
    (token, user_id.parse().unwrap(), deck_id)
}

async fn import_archidekt(
    pool: &sqlx::PgPool,
    user_id: Uuid,
    deck_id: Uuid,
    cards: Vec<ArchidektCard>,
    commanders: Vec<ArchidektCard>,
) {
    let db = Postgres::from_pool(pool.clone());
    let deck = ArchidektDeck {
        cards,
        format: Some(Format::Commander),
        commanders,
    };
    Service::new(db.clone(), db)
        .import_archidekt_deck(user_id, deck_id, &deck, Board::Deck, true, ImportMode::Add)
        .await
        .unwrap();
}

/// The deck's printings with their finish, in id order.
async fn rows(pool: &sqlx::PgPool, deck_id: Uuid) -> Vec<(Uuid, String)> {
    sqlx::query_as(
        "SELECT scryfall_data_id, finish FROM deck_cards WHERE deck_id = $1 \
         ORDER BY scryfall_data_id",
    )
    .bind(deck_id)
    .fetch_all(pool)
    .await
    .unwrap()
}

/// Two printings of `name`: the default one, with no price, and the one with a price.
async fn seed_default_and_priced(pool: &sqlx::PgPool, name: &str, type_line: &str) -> (Uuid, Uuid) {
    let oracle = Uuid::new_v4();
    let printing = |set: &str| -> CardFixture {
        card(name)
            .oracle(Some(oracle))
            .type_line(type_line)
            .set(set, set)
            .finishes(&["nonfoil", "foil"])
    };
    // The set code breaks a tie between printings, so one of these two is the default.
    let [first, last] = [printing("aaa"), printing("zzz")];
    seed_cards(pool, &[first.clone(), last.clone()]).await;
    let default: Uuid = sqlx::query_scalar("SELECT id FROM latest_cards WHERE oracle_id = $1")
        .bind(oracle)
        .fetch_one(pool)
        .await
        .unwrap();
    let priced = if default == first.id() {
        last.id()
    } else {
        first.id()
    };
    sqlx::query(
        "UPDATE scryfall_data SET prices = jsonb_build_object('usd', '1.59') WHERE id = $1",
    )
    .bind(priced)
    .execute(pool)
    .await
    .unwrap();
    (default, priced)
}

#[sqlx::test]
async fn an_unknown_printing_lands_the_one_a_pasted_list_lands(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (_, priced) = seed_default_and_priced(&pool, "Contract from Below", "Sorcery").await;

    let (token, _, pasted) = blank_deck(&app, "pastes").await;
    let (status, body) = app
        .post(
            &import_deck_cards_route(pasted),
            json!({ "text": "1 Contract from Below *F*", "mode": "add" }),
            Some(&token),
        )
        .await;
    assert!(status.is_success(), "import: {body}");

    let (_, user_id, deck_id) = blank_deck(&app, "links").await;
    let unknown = entry(
        Uuid::new_v4(),
        "Contract from Below",
        Some(CardFinish::Foil),
    );
    import_archidekt(&pool, user_id, deck_id, vec![unknown], vec![]).await;

    let landed = rows(&pool, deck_id).await;
    assert_eq!(landed, [(priced, "foil".to_owned())]);
    assert_eq!(landed, rows(&pool, pasted).await);
}

#[sqlx::test]
async fn a_known_printing_lands_exactly(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (default, _) = seed_default_and_priced(&pool, "Savannah", "Land").await;
    let (_, user_id, deck_id) = blank_deck(&app, "exact").await;
    let known = entry(default, "Savannah", None);
    import_archidekt(&pool, user_id, deck_id, vec![known], vec![]).await;
    assert_eq!(
        rows(&pool, deck_id).await,
        [(default, "nonfoil".to_owned())]
    );
}

#[sqlx::test]
async fn an_unknown_printing_with_no_priced_one_lands_the_default(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let opt = card("Opt").type_line("Instant");
    seed_cards(&pool, std::slice::from_ref(&opt)).await;
    let (_, user_id, deck_id) = blank_deck(&app, "unpriced").await;
    let unknown = entry(Uuid::new_v4(), "Opt", None);
    import_archidekt(&pool, user_id, deck_id, vec![unknown], vec![]).await;
    assert_eq!(
        rows(&pool, deck_id).await,
        [(opt.id(), "nonfoil".to_owned())]
    );
}

#[sqlx::test]
async fn unknown_commanders_fill_their_own_slots_with_priced_printings(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (_, wyll) = seed_default_and_priced(
        &pool,
        "Wyll, Blade of Frontiers",
        "Legendary Creature — Human Warlock",
    )
    .await;
    let (_, giants) = seed_default_and_priced(
        &pool,
        "Raised by Giants",
        "Legendary Enchantment — Background",
    )
    .await;
    let (_, user_id, deck_id) = blank_deck(&app, "background").await;
    let commanders = vec![
        entry(Uuid::new_v4(), "Raised by Giants", None),
        entry(Uuid::new_v4(), "Wyll, Blade of Frontiers", None),
    ];
    import_archidekt(&pool, user_id, deck_id, commanders.clone(), commanders).await;

    let zone: (Option<Uuid>, Option<Uuid>, Option<Uuid>) = sqlx::query_as(
        "SELECT commander_id, partner_commander_id, background_id FROM decks WHERE id = $1",
    )
    .bind(deck_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(zone, (Some(wyll), None, Some(giants)));
    assert!(
        rows(&pool, deck_id).await.is_empty(),
        "commanders stay off the board"
    );
}

#[sqlx::test]
async fn a_count_too_large_to_add_up_is_listed_once(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let opt = card("Opt").type_line("Instant");
    seed_cards(&pool, std::slice::from_ref(&opt)).await;
    let (_, user_id, deck_id) = blank_deck(&app, "toomany").await;
    let copies = |quantity| ArchidektCard {
        quantity,
        ..entry(opt.id(), "Opt", None)
    };
    let deck = ArchidektDeck {
        cards: vec![copies(i32::MAX), copies(1)],
        format: None,
        commanders: vec![],
    };
    let db = Postgres::from_pool(pool.clone());
    let result = Service::new(db.clone(), db)
        .import_archidekt_deck(user_id, deck_id, &deck, Board::Deck, true, ImportMode::Add)
        .await
        .unwrap();
    let listed: Vec<(&str, &str)> = result
        .unresolved
        .iter()
        .map(|u| (u.name.as_str(), u.reason.as_str()))
        .collect();
    assert_eq!(listed, [("Opt", "quantity too large")]);
    assert_eq!(rows(&pool, deck_id).await, [], "nothing lands");
}
