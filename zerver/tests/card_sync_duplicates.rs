//! A sync batch that holds one card more than once lands in the bulk statement, stores the
//! last copy, as the card-by-card retry would, and counts the card once.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a test: helpers outside #[test] fns unwrap and index the fixture's JSON, and a panic is the failure report"
)]

use serde_json::Value;
use uuid::Uuid;
use zwipe::domain::card::models::zervice_metrics::ZerviceMetrics;
use zwipe::domain::card::ports::CardRepository;
use zwipe::outbound::sqlx::postgres::Postgres;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::ScryfallData;

/// One real printing, the template the test's printings are made from.
const CARD: &str = include_str!("fixtures/share_preview_card.json");

/// The id of printing `n`.
fn id(n: u128) -> Uuid {
    Uuid::from_u128(0xd0b1_0000 | n)
}

/// Printing `n` of its own card, named `name`: two copies of one printing differ only in it.
fn printing(n: u128, name: &str) -> ScryfallData {
    let mut card: Value = serde_json::from_str::<Value>(CARD).unwrap()["scryfall_data"].clone();
    card["id"] = Value::String(id(n).to_string());
    card["oracle_id"] = Value::String(Uuid::from_u128(0x0a1c_0000 | n).to_string());
    card["name"] = Value::String(name.to_string());
    card["collector_number"] = Value::String(n.to_string());
    card["mtgo_id"] = Value::Null;
    card["mtgo_foil_id"] = Value::Null;
    serde_json::from_value(card).unwrap()
}

/// The name stored for printing `n`.
async fn stored_name(pool: &sqlx::PgPool, n: u128) -> String {
    sqlx::query_scalar("SELECT name FROM scryfall_data WHERE id = $1")
        .bind(id(n))
        .fetch_one(pool)
        .await
        .unwrap()
}

/// The names of the cards a batch returned, in order. The card-by-card retry returns none.
fn names(cards: &[Card]) -> Vec<&str> {
    cards
        .iter()
        .map(|card| card.scryfall_data.name.as_str())
        .collect()
}

/// Four entries for three cards, the first and last being copies of one.
fn copies_apart() -> [ScryfallData; 4] {
    [
        printing(1, "First copy"),
        printing(2, "Second card"),
        printing(3, "Third card"),
        printing(1, "Last copy"),
    ]
}

#[sqlx::test]
async fn copies_apart_in_a_batch_upsert_land_in_bulk_as_the_last(pool: sqlx::PgPool) {
    let repo = Postgres::from_pool(pool.clone());
    let mut metrics = ZerviceMetrics::new();
    let cards = repo
        .batch_upsert(&copies_apart(), 100, &mut metrics)
        .await
        .unwrap();

    assert_eq!(stored_name(&pool, 1).await, "Last copy");
    assert_eq!(names(&cards), ["Second card", "Third card", "Last copy"]);
    assert_eq!(metrics.upserted_count(), 3, "each card counts once");
    assert_eq!(metrics.error_count(), 0);
}

#[sqlx::test]
async fn copies_apart_in_a_nightly_batch_land_in_bulk_as_the_last(pool: sqlx::PgPool) {
    let repo = Postgres::from_pool(pool.clone());
    let mut metrics = ZerviceMetrics::new();
    let cards = repo
        .batch_delta_upsert(&copies_apart(), 100, &mut metrics, None)
        .await
        .unwrap();

    assert_eq!(stored_name(&pool, 1).await, "Last copy");
    assert_eq!(names(&cards), ["Second card", "Third card", "Last copy"]);
    assert_eq!(metrics.upserted_count(), 3, "each card counts once");
    assert_eq!(metrics.skipped_count(), 0);
    assert_eq!(metrics.error_count(), 0);
}

#[sqlx::test]
async fn neighboring_copies_store_the_last(pool: sqlx::PgPool) {
    let repo = Postgres::from_pool(pool.clone());
    let mut metrics = ZerviceMetrics::new();
    let copies = [printing(1, "First copy"), printing(1, "Last copy")];
    repo.batch_upsert(&copies, 100, &mut metrics).await.unwrap();

    assert_eq!(stored_name(&pool, 1).await, "Last copy");
    assert_eq!(metrics.upserted_count(), 1);
}

#[sqlx::test]
async fn a_nightly_batch_whose_last_copy_is_stored_leaves_it_stored(pool: sqlx::PgPool) {
    let repo = Postgres::from_pool(pool.clone());
    let mut metrics = ZerviceMetrics::new();
    repo.batch_delta_upsert(&[printing(1, "Last copy")], 100, &mut metrics, None)
        .await
        .unwrap();

    let mut metrics = ZerviceMetrics::new();
    repo.batch_delta_upsert(&copies_apart(), 100, &mut metrics, None)
        .await
        .unwrap();

    assert_eq!(stored_name(&pool, 1).await, "Last copy");
    assert_eq!(metrics.upserted_count(), 2, "the two other cards");
    assert_eq!(metrics.skipped_count(), 1, "the unchanged card counts once");
    assert_eq!(metrics.error_count(), 0);
}
