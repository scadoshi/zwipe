//! With a Set picked, Rarity, Artist and Price read the card's printing in that set, and the
//! results show that printing.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    reason = "a test: helpers outside #[test] fns unwrap, and a panic is the failure report"
)]

mod common;

use common::{card, seed_cards};
use serde_json::{Value, json};
use uuid::Uuid;
use zwipe::domain::card::ports::CardRepository;
use zwipe::outbound::sqlx::postgres::Postgres;
use zwipe_core::domain::card::search_card::card_filter::CardQuery;

/// The (name, collector number) of each printing a search shows, in the order served.
async fn shown(repo: &Postgres, criteria: &Value) -> Vec<(String, String)> {
    let query: CardQuery = serde_json::from_value(criteria.clone()).unwrap();
    repo.search_scryfall_data(&query)
        .await
        .unwrap()
        .into_iter()
        .map(|printing| (printing.name, printing.collector_number))
        .collect()
}

#[sqlx::test]
async fn rarity_artist_and_price_read_the_printing_in_the_picked_set(pool: sqlx::PgPool) {
    let counter = Some(Uuid::from_u128(0x0b1));
    let tower = Some(Uuid::from_u128(0x0b2));
    let ring = Some(Uuid::from_u128(0x0b3));
    let masters = |name: &str| card(name).set("cmm", "Masters");
    let other = |name: &str| card(name).set("oth", "Other");
    seed_cards(
        &pool,
        &[
            // Among equal printings the view picks the lowest collector number: the one in Other.
            other("Counter")
                .oracle(counter)
                .collector_number("1")
                .rarity("rare")
                .artist("Ann")
                .usd("9.00"),
            masters("Counter")
                .oracle(counter)
                .collector_number("30")
                .rarity("common")
                .artist("Bo")
                .usd("1.00"),
            other("Tower")
                .oracle(tower)
                .collector_number("2")
                .rarity("common")
                .artist("Bo")
                .usd("1.00"),
            masters("Tower")
                .oracle(tower)
                .collector_number("20")
                .rarity("rare")
                .artist("Ann")
                .usd("9.00"),
            // Two printings in the picked set: a common by Bo, then a rare by Ann.
            masters("Ring")
                .oracle(ring)
                .collector_number("10")
                .rarity("common")
                .artist("Bo")
                .usd("1.00"),
            masters("Ring")
                .oracle(ring)
                .collector_number("40")
                .rarity("rare")
                .artist("Ann")
                .usd("9.00"),
        ],
    )
    .await;
    let repo = Postgres::from_pool(pool);

    let commons: &[(&str, &str)] = &[("Counter", "30"), ("Ring", "10")];
    let rares: &[(&str, &str)] = &[("Ring", "40"), ("Tower", "20")];
    let cases: [(Value, &[(&str, &str)]); 12] = [
        (json!({ "rarity_equals_any": ["common"] }), commons),
        (json!({ "rarity_equals_any": ["rare"] }), rares),
        (json!({ "rarity_excludes_any": ["rare"] }), commons),
        (json!({ "rarity_excludes_any": ["common"] }), rares),
        (json!({ "artist_equals_any": ["Bo"] }), commons),
        (json!({ "artist_equals_any": ["Ann"] }), rares),
        (json!({ "artist_excludes_any": ["Ann"] }), commons),
        (json!({ "artist_excludes_any": ["Bo"] }), rares),
        (json!({ "price_max": 2.0 }), commons),
        (json!({ "price_min": 5.0 }), rares),
        // One printing has to answer every filter.
        (
            json!({ "rarity_equals_any": ["rare"], "artist_equals_any": ["Bo"] }),
            &[],
        ),
        (
            json!({ "rarity_equals_any": ["common"], "price_max": 2.0, "artist_equals_any": ["Bo"] }),
            commons,
        ),
    ];
    for (mut criteria, expected) in cases {
        if let Some(fields) = criteria.as_object_mut() {
            fields.insert("set_equals_any".to_owned(), json!(["Masters"]));
        }
        let mut got = shown(&repo, &criteria).await;
        got.sort_unstable();
        let expected: Vec<(String, String)> = expected
            .iter()
            .map(|(name, number)| ((*name).to_owned(), (*number).to_owned()))
            .collect();
        assert_eq!(got, expected, "{criteria}");
    }

    // The Collector number order places a card by the printing it shows.
    let by_number = json!({
        "set_equals_any": ["Masters"], "rarity_equals_any": ["rare"],
        "order_by": "CollectorNumber", "direction": "ascending",
    });
    let numbers: Vec<String> = shown(&repo, &by_number)
        .await
        .into_iter()
        .map(|(_, number)| number)
        .collect();
    assert_eq!(numbers, ["20", "40"]);

    // With no Set picked the view's own printing answers, and is the one shown.
    let mut got = shown(&repo, &json!({ "rarity_equals_any": ["common"] })).await;
    got.sort_unstable();
    assert_eq!(
        got,
        [
            ("Ring".to_owned(), "10".to_owned()),
            ("Tower".to_owned(), "2".to_owned())
        ]
    );
}
