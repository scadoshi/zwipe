//! A deck's owned counts against a real database: the caller's collection's copies of each of
//! the deck's cards, by oracle id, summed over every printing held, the command zone counted as
//! the deck's; a card the collection lacks left out, and another user's deck not found.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    reason = "a test: helpers outside #[test] fns unwrap, and a panic is the failure report"
)]

mod common;

use axum::http::StatusCode;
use common::{CardFixture, TestApp, card, seed_cards};
use serde_json::{Value, json};
use uuid::Uuid;
use zwipe_core::http::paths::collection_owned_route;

struct Cards {
    commander: CardFixture,
    sol_a: CardFixture,
    sol_b: CardFixture,
    forest: CardFixture,
    bolt: CardFixture,
}

async fn seeded(pool: &sqlx::PgPool) -> Cards {
    let sol = Some(Uuid::from_u128(0x5017));
    let cards = Cards {
        commander: card("Hazel of the Rootbloom"),
        sol_a: card("Sol Ring").oracle(sol),
        sol_b: card("Sol Ring").oracle(sol),
        forest: card("Forest"),
        bolt: card("Lightning Bolt"),
    };
    seed_cards(
        pool,
        &[
            cards.commander.clone(),
            cards.sol_a.clone(),
            cards.sol_b.clone(),
            cards.forest.clone(),
            cards.bolt.clone(),
        ],
    )
    .await;
    cards
}

/// A deck of `user_id`'s led by `commander`, holding each of `cards` with its copies.
async fn deck(
    pool: &sqlx::PgPool,
    user_id: &str,
    commander: &CardFixture,
    cards: &[(&CardFixture, i32)],
) -> Uuid {
    let deck_id: Uuid = sqlx::query_scalar(
        "INSERT INTO decks (name, user_id, commander_id) VALUES ('Owned', $1::uuid, $2) RETURNING id",
    )
    .bind(user_id)
    .bind(commander.id())
    .fetch_one(pool)
    .await
    .unwrap();
    for (printing, copies) in cards {
        sqlx::query(
            "INSERT INTO deck_cards (deck_id, scryfall_data_id, oracle_id, quantity) \
             VALUES ($1, $2, $3, $4)",
        )
        .bind(deck_id)
        .bind(printing.id())
        .bind(printing.oracle_id().unwrap())
        .bind(copies)
        .execute(pool)
        .await
        .unwrap();
    }
    deck_id
}

/// Puts `copies` of `printing` in `finish` into `user_id`'s collection.
async fn own(
    pool: &sqlx::PgPool,
    user_id: &str,
    printing: &CardFixture,
    finish: &str,
    copies: i32,
) {
    sqlx::query(
        "INSERT INTO collection_cards (user_id, scryfall_data_id, oracle_id, finish, quantity) \
         VALUES ($1::uuid, $2, $3, $4, $5)",
    )
    .bind(user_id)
    .bind(printing.id())
    .bind(printing.oracle_id().unwrap())
    .bind(finish)
    .bind(copies)
    .execute(pool)
    .await
    .unwrap();
}

fn oracle(fixture: &CardFixture) -> String {
    fixture.oracle_id().unwrap().to_string()
}

#[sqlx::test]
async fn a_deck_s_cards_count_every_printing_held_and_leave_out_the_unowned(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let c = seeded(&pool).await;
    let (token, uid) = app.register("owner").await;
    let deck_id = deck(
        &pool,
        &uid,
        &c.commander,
        &[(&c.sol_a, 1), (&c.forest, 8), (&c.bolt, 1)],
    )
    .await;
    own(&pool, &uid, &c.commander, "nonfoil", 1).await;
    own(&pool, &uid, &c.sol_a, "nonfoil", 1).await;
    own(&pool, &uid, &c.sol_b, "foil", 2).await;
    own(&pool, &uid, &c.forest, "nonfoil", 5).await;

    let (status, body) = app
        .get(&collection_owned_route(deck_id), Some(&token))
        .await;

    assert_eq!(status, StatusCode::OK, "{body}");
    let mut want = serde_json::Map::new();
    want.insert(oracle(&c.commander), json!(1));
    want.insert(oracle(&c.sol_a), json!(3));
    want.insert(oracle(&c.forest), json!(5));
    assert_eq!(
        body,
        json!({ "owned": Value::Object(want) }),
        "Sol Ring sums both printings and both finishes; Bolt isn't owned; the commander counts"
    );
}

#[sqlx::test]
async fn an_empty_collection_owns_nothing_and_another_user_s_deck_is_not_found(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let c = seeded(&pool).await;
    let (token, uid) = app.register("empty").await;
    let (other_token, other) = app.register("other").await;
    let mine = deck(&pool, &uid, &c.commander, &[(&c.bolt, 1)]).await;
    let theirs = deck(&pool, &other, &c.commander, &[(&c.bolt, 1)]).await;
    own(&pool, &other, &c.bolt, "nonfoil", 4).await;

    let (status, body) = app.get(&collection_owned_route(mine), Some(&token)).await;
    assert_eq!(
        (status, body),
        (StatusCode::OK, json!({ "owned": {} })),
        "an empty collection"
    );
    let (status, _) = app.get(&collection_owned_route(theirs), Some(&token)).await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "another user's deck, whatever it holds"
    );
    let (status, body) = app
        .get(&collection_owned_route(theirs), Some(&other_token))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["owned"][oracle(&c.bolt)],
        json!(4),
        "its owner's own copies"
    );
    let (status, _) = app
        .get("/api/collection/owned?deck_id=not-a-uuid", Some(&token))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
