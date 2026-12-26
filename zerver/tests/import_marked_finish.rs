//! An import line marked foil or etched that names no printing in the catalog lands the
//! cheapest printing sold in that finish, from a pasted list and from Archidekt alike.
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
use zwipe_core::domain::deck::{Board, ImportMode};
use zwipe_core::http::paths::{DECK_ROUTE, import_deck_cards_route};

const NAME: &str = "Mox Diamond";

/// What sets one printing apart from the others.
type Edit = fn(CardFixture) -> CardFixture;

/// Printings of one card, each made from a set code by `edit`.
fn printings<const N: usize>(sets: [(&str, Edit); N]) -> [CardFixture; N] {
    let oracle = Uuid::new_v4();
    sets.map(|(set, edit)| edit(card(NAME).oracle(Some(oracle)).set(set, set)))
}

/// A new empty deck, as `(token, user_id, deck_id)`.
async fn blank_deck(app: &TestApp, username: &str) -> (String, Uuid, Uuid) {
    let (token, user_id) = app.register_verified(username).await;
    let (status, deck) = app
        .post(DECK_ROUTE, json!({ "name": "Blank" }), Some(&token))
        .await;
    assert_eq!(status, StatusCode::CREATED, "deck create: {deck}");
    let deck_id = deck["id"].as_str().unwrap().parse().unwrap();
    (token, user_id.parse().unwrap(), deck_id)
}

/// The one printing a deck holds, with its finish.
async fn landed(pool: &sqlx::PgPool, deck_id: Uuid) -> (Uuid, String) {
    sqlx::query_as("SELECT scryfall_data_id, finish FROM deck_cards WHERE deck_id = $1")
        .bind(deck_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// What `line` lands in a new deck.
async fn paste(pool: &sqlx::PgPool, username: &str, line: &str) -> (Uuid, String) {
    let app = TestApp::new(pool.clone());
    let (token, _, deck_id) = blank_deck(&app, username).await;
    let (status, body) = app
        .post(
            &import_deck_cards_route(deck_id),
            json!({ "text": line, "mode": "add" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{line}: {body}");
    landed(pool, deck_id).await
}

/// What an Archidekt card with a printing id nobody holds lands in a new deck.
async fn link(pool: &sqlx::PgPool, username: &str, finish: Option<CardFinish>) -> (Uuid, String) {
    let app = TestApp::new(pool.clone());
    let (_, user_id, deck_id) = blank_deck(&app, username).await;
    let deck = ArchidektDeck {
        cards: vec![ArchidektCard {
            scryfall_id: Uuid::new_v4(),
            name: NAME.to_owned(),
            quantity: 1,
            finish,
        }],
        format: None,
        commanders: vec![],
    };
    let db = Postgres::from_pool(pool.clone());
    Service::new(db.clone(), db)
        .import_archidekt_deck(user_id, deck_id, &deck, Board::Deck, true, ImportMode::Add)
        .await
        .unwrap();
    landed(pool, deck_id).await
}

#[sqlx::test]
async fn a_marked_line_lands_the_cheapest_printing_sold_in_its_finish(pool: sqlx::PgPool) {
    // The foil prices run against the nonfoil ones, so ranking by the wrong price shows.
    let all = printings([
        ("aaa", |c| c.usd("1.00")),
        ("bbb", |c| {
            c.usd("2.00")
                .finishes(&["nonfoil", "foil"])
                .usd_finished(Some("90.00"), None)
        }),
        ("ccc", |c| {
            c.usd("3.00")
                .finishes(&["nonfoil", "foil"])
                .usd_finished(Some("40.00"), None)
        }),
        ("ddd", |c| {
            c.finishes(&["etched"]).usd_finished(None, Some("60.00"))
        }),
    ]);
    seed_cards(&pool, &all).await;
    let [nonfoil, _, foil, etched] = all.map(|c| c.id());

    for (n, line, want) in [
        (0, "1 Mox Diamond", (nonfoil, "nonfoil")),
        (1, "1 Mox Diamond *F*", (foil, "foil")),
        (2, "1 Mox Diamond *E*", (etched, "etched")),
        (3, "1 Mox Diamond (ZZZ) 9 *F*", (foil, "foil")),
    ] {
        let got = paste(&pool, &format!("pastes{n}"), line).await;
        assert_eq!((got.0, got.1.as_str()), want, "{line}");
    }
    for (n, finish, want) in [
        (0, None, (nonfoil, "nonfoil")),
        (1, Some(CardFinish::Nonfoil), (nonfoil, "nonfoil")),
        (2, Some(CardFinish::Foil), (foil, "foil")),
        (3, Some(CardFinish::Etched), (etched, "etched")),
    ] {
        let got = link(&pool, &format!("links{n}"), finish).await;
        assert_eq!((got.0, got.1.as_str()), want, "{finish:?}");
    }
}

#[sqlx::test]
async fn a_mark_no_printing_is_sold_in_lands_what_a_bare_line_lands(pool: sqlx::PgPool) {
    let all = printings([
        ("aaa", |c| c.usd("5.00")),
        ("bbb", |c| c.usd("1.00")),
        ("ccc", |c| c),
    ]);
    seed_cards(&pool, &all).await;
    let want = (all[1].id(), "nonfoil".to_owned());
    assert_eq!(paste(&pool, "bare", "1 Mox Diamond").await, want);
    assert_eq!(paste(&pool, "marked", "1 Mox Diamond *F*").await, want);
    assert_eq!(link(&pool, "linked", Some(CardFinish::Foil)).await, want);
}

#[sqlx::test]
async fn a_promo_lands_only_where_no_other_printing_is_sold_in_the_finish(pool: sqlx::PgPool) {
    let all = printings([
        ("aaa", |c| c.usd("1.00")),
        ("bbb", |c| {
            c.promo(true)
                .finishes(&["foil", "etched"])
                .usd_finished(Some("2.00"), Some("4.00"))
        }),
        ("ccc", |c| {
            c.finishes(&["foil"]).usd_finished(Some("9.00"), None)
        }),
    ]);
    seed_cards(&pool, &all).await;
    let [_, promo, foil] = all.map(|c| c.id());
    assert_eq!(
        paste(&pool, "regular", "1 Mox Diamond *F*").await,
        (foil, "foil".to_owned())
    );
    assert_eq!(
        paste(&pool, "promo", "1 Mox Diamond *E*").await,
        (promo, "etched".to_owned())
    );
}

/// Moves the printing in `set` to `released`, with `prices` merged over the ones it has.
async fn revise(pool: &sqlx::PgPool, set: &str, released: &str, prices: serde_json::Value) {
    sqlx::query(
        "UPDATE scryfall_data SET released_at = $2::text::date, prices = prices || $3 WHERE set = $1",
    )
    .bind(set)
    .bind(released)
    .bind(prices)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test]
async fn a_finish_sold_only_unpriced_lands_its_newest_regular_printing(pool: sqlx::PgPool) {
    let all = printings([
        ("aaa", |c| c.usd("1.00")),
        ("bbb", |c| c.finishes(&["foil", "etched"])),
        ("ccc", |c| c.finishes(&["foil", "etched"])),
        ("ddd", |c| c.promo(true).finishes(&["foil", "etched"])),
    ]);
    seed_cards(&pool, &all).await;
    // The newest regular one carries a price too low to believe, which must not rank it.
    revise(&pool, "bbb", "2021-01-01", json!({})).await;
    let bad = json!({ "usd_foil": "1.00", "eur_foil": "50.00" });
    revise(&pool, "ccc", "2022-01-01", bad).await;
    revise(&pool, "ddd", "2023-01-01", json!({})).await;
    let [nonfoil, _, newest, _] = all.map(|c| c.id());

    for (n, line, want) in [
        (0, "1 Mox Diamond", (nonfoil, "nonfoil")),
        (1, "1 Mox Diamond *F*", (newest, "foil")),
        (2, "1 Mox Diamond *E*", (newest, "etched")),
    ] {
        let got = paste(&pool, &format!("pastes{n}"), line).await;
        assert_eq!((got.0, got.1.as_str()), want, "{line}");
    }
    assert_eq!(
        link(&pool, "linked", Some(CardFinish::Foil)).await,
        (newest, "foil".to_owned())
    );
}

#[sqlx::test]
async fn a_priced_printing_lands_before_an_unpriced_one(pool: sqlx::PgPool) {
    let all = printings([
        ("aaa", |c| c.usd("1.00")),
        ("bbb", |c| {
            c.promo(true)
                .finishes(&["foil"])
                .usd_finished(Some("9.00"), None)
        }),
        ("ccc", |c| c.finishes(&["foil"])),
        ("ddd", |c| c.finishes(&["foil"])),
    ]);
    seed_cards(&pool, &all).await;
    let bad = json!({ "usd_foil": "1.00", "eur_foil": "50.00" });
    revise(&pool, "ddd", "2022-01-01", bad).await;
    let want = (all[1].id(), "foil".to_owned());
    assert_eq!(paste(&pool, "pasted", "1 Mox Diamond *F*").await, want);
}

#[sqlx::test]
async fn an_unpriced_promo_lands_when_it_is_the_only_one_in_the_finish(pool: sqlx::PgPool) {
    let all = printings([
        ("aaa", |c| c.usd("1.00")),
        ("bbb", |c| c.promo(true).finishes(&["foil"])),
    ]);
    seed_cards(&pool, &all).await;
    let want = (all[1].id(), "foil".to_owned());
    assert_eq!(paste(&pool, "pasted", "1 Mox Diamond *F*").await, want);
}

#[sqlx::test]
async fn an_unpriced_finish_lands_what_an_unmarked_line_lands_when_sold_in_it(pool: sqlx::PgPool) {
    let all = printings([
        ("aaa", |c| c.usd("1.00").finishes(&["nonfoil", "foil"])),
        ("bbb", |c| c.finishes(&["foil", "etched"]).stamp("triangle")),
    ]);
    seed_cards(&pool, &all).await;
    revise(&pool, "bbb", "2099-01-01", json!({})).await;
    let [unmarked, newest] = all.map(|c| c.id());

    // First the unmarked line lands the cheapest nonfoil printing, then, with no price left,
    // the card's default one.
    for step in ["priced", "default"] {
        if step == "default" {
            revise(&pool, "aaa", "2020-01-01", json!({ "usd": null })).await;
        }
        for (n, line, want) in [
            (0, "1 Mox Diamond", (unmarked, "nonfoil")),
            (1, "1 Mox Diamond *F*", (unmarked, "foil")),
            (2, "1 Mox Diamond *E*", (newest, "etched")),
        ] {
            let got = paste(&pool, &format!("{step}{n}"), line).await;
            assert_eq!((got.0, got.1.as_str()), want, "{step}: {line}");
        }
        assert_eq!(
            link(&pool, &format!("{step}link"), Some(CardFinish::Foil)).await,
            (unmarked, "foil".to_owned()),
            "{step}"
        );
    }
}
