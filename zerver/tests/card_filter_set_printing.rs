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

/// One search's (name, collector number) rows, a page of one card at a time.
async fn shown_page_by_page(repo: &Postgres, criteria: &Value) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    for offset in 0..10 {
        let mut page = criteria.clone();
        if let Some(fields) = page.as_object_mut() {
            fields.insert("limit".to_owned(), json!(1));
            fields.insert("offset".to_owned(), json!(offset));
        }
        let found = shown(repo, &page).await;
        if found.is_empty() {
            break;
        }
        rows.extend(found);
    }
    rows
}

#[sqlx::test]
async fn a_sort_reads_the_printing_in_the_picked_set(pool: sqlx::PgPool) {
    let alpha = Some(Uuid::from_u128(0x0c1));
    let beta = Some(Uuid::from_u128(0x0c2));
    let gamma = Some(Uuid::from_u128(0x0c3));
    let delta = Some(Uuid::from_u128(0x0c4));
    let masters = |name: &str| card(name).set("cmm", "Masters");
    let other = |name: &str| card(name).set("oth", "Other");
    seed_cards(
        &pool,
        &[
            other("Alpha")
                .oracle(alpha)
                .collector_number("1")
                .rarity("mythic")
                .usd("50.00"),
            masters("Alpha")
                .oracle(alpha)
                .collector_number("10")
                .rarity("common")
                .usd("1.00"),
            // Dearer, but a promo, so the results show number 10.
            masters("Alpha")
                .oracle(alpha)
                .collector_number("11")
                .rarity("special")
                .usd("99.00")
                .promo(true),
            other("Beta")
                .oracle(beta)
                .collector_number("2")
                .rarity("common"),
            masters("Beta")
                .oracle(beta)
                .collector_number("20")
                .rarity("mythic")
                .usd("30.00"),
            other("Gamma")
                .oracle(gamma)
                .collector_number("3")
                .rarity("rare")
                .usd("20.00"),
            masters("Gamma")
                .oracle(gamma)
                .collector_number("30")
                .rarity("rare"),
            // The view picks number 40 for its stamp. It is in the set, so it stays the one shown.
            masters("Delta")
                .oracle(delta)
                .collector_number("40")
                .rarity("uncommon")
                .usd("5.00"),
            masters("Delta")
                .oracle(delta)
                .collector_number("41")
                .rarity("special")
                .usd("70.00")
                .stamp("triangle"),
        ],
    )
    .await;
    for (number, year) in [
        ("1", 2023),
        ("10", 2010),
        ("11", 2024),
        ("2", 2021),
        ("20", 2012),
        ("3", 2022),
        ("30", 2011),
        ("40", 2009),
        ("41", 2013),
    ] {
        sqlx::query(
            "UPDATE scryfall_data SET released_at = make_date($2, 1, 1), \
             prices = prices || jsonb_build_object('eur', prices->'usd', 'tix', prices->'usd') \
             WHERE collector_number = $1",
        )
        .bind(number)
        .bind(year)
        .execute(&pool)
        .await
        .unwrap();
    }
    sqlx::query("REFRESH MATERIALIZED VIEW latest_cards")
        .execute(&pool)
        .await
        .unwrap();
    let repo = Postgres::from_pool(pool);

    let in_set: &[(&str, &[(&str, &str)])] = &[
        (
            "PriceUsd",
            &[
                ("Beta", "20"),
                ("Delta", "40"),
                ("Alpha", "10"),
                ("Gamma", "30"),
            ],
        ),
        (
            "PriceEur",
            &[
                ("Beta", "20"),
                ("Delta", "40"),
                ("Alpha", "10"),
                ("Gamma", "30"),
            ],
        ),
        (
            "PriceTix",
            &[
                ("Beta", "20"),
                ("Delta", "40"),
                ("Alpha", "10"),
                ("Gamma", "30"),
            ],
        ),
        (
            "Rarity",
            &[
                ("Beta", "20"),
                ("Gamma", "30"),
                ("Delta", "40"),
                ("Alpha", "10"),
            ],
        ),
        (
            "ReleasedAt",
            &[
                ("Beta", "20"),
                ("Gamma", "30"),
                ("Alpha", "10"),
                ("Delta", "40"),
            ],
        ),
    ];
    // With no Set picked the view's own printing gives the order, and is the one shown.
    let in_any: &[(&str, &[(&str, &str)])] = &[
        (
            "PriceUsd",
            &[("Alpha", "1"), ("Gamma", "3"), ("Delta", "40")],
        ),
        (
            "Rarity",
            &[
                ("Alpha", "1"),
                ("Gamma", "3"),
                ("Delta", "40"),
                ("Beta", "2"),
            ],
        ),
        (
            "ReleasedAt",
            &[
                ("Alpha", "1"),
                ("Gamma", "3"),
                ("Beta", "2"),
                ("Delta", "40"),
            ],
        ),
    ];
    for (sets, orders) in [(json!(["Masters"]), in_set), (Value::Null, in_any)] {
        for (order_by, expected) in orders {
            let mut expected: Vec<(String, String)> = expected
                .iter()
                .map(|(name, number)| ((*name).to_owned(), (*number).to_owned()))
                .collect();
            for direction in ["descending", "ascending"] {
                let criteria = json!({
                    "set_equals_any": sets, "order_by": order_by, "direction": direction,
                });
                assert_eq!(shown(&repo, &criteria).await, expected, "{criteria}");
                assert_eq!(
                    shown_page_by_page(&repo, &criteria).await,
                    expected,
                    "a card a page, {criteria}"
                );
                expected.reverse();
                // Gamma has no price in the set, so it comes last in both directions.
                if !sets.is_null() && order_by.starts_with("Price") {
                    expected.rotate_left(1);
                }
            }
        }
    }
}

#[sqlx::test]
async fn promo_no_reads_the_printing_in_the_picked_set(pool: sqlx::PgPool) {
    let one = Some(Uuid::from_u128(0x0d1));
    let two = Some(Uuid::from_u128(0x0d2));
    let three = Some(Uuid::from_u128(0x0d3));
    let masters = |name: &str| card(name).set("cmm", "Masters");
    let other = |name: &str| card(name).set("oth", "Other");
    seed_cards(
        &pool,
        &[
            // Only a promo in the picked set.
            other("One").oracle(one).collector_number("1"),
            masters("One")
                .oracle(one)
                .collector_number("10")
                .promo(true),
            // Both kinds in the picked set.
            masters("Two")
                .oracle(two)
                .collector_number("20")
                .promo(true),
            masters("Two").oracle(two).collector_number("21"),
            // The view picks the paper promo in Other over the digital one in the set.
            other("Three")
                .oracle(three)
                .collector_number("3")
                .promo(true),
            masters("Three")
                .oracle(three)
                .collector_number("30")
                .digital(true),
        ],
    )
    .await;
    let repo = Postgres::from_pool(pool);
    let cases: [(Value, &[(&str, &str)]); 3] = [
        (
            json!({ "set_equals_any": ["Masters"], "promo": false }),
            &[("Three", "30"), ("Two", "21")],
        ),
        (
            json!({ "set_equals_any": ["Masters"], "promo": true }),
            &[("One", "10"), ("Two", "20")],
        ),
        (json!({ "promo": false }), &[("One", "1"), ("Two", "21")]),
    ];
    for (criteria, expected) in cases {
        let mut got = shown(&repo, &criteria).await;
        got.sort_unstable();
        let expected: Vec<(String, String)> = expected
            .iter()
            .map(|(name, number)| ((*name).to_owned(), (*number).to_owned()))
            .collect();
        assert_eq!(got, expected, "{criteria}");
    }
}

#[sqlx::test]
async fn a_price_sort_reads_a_foil_only_printings_foil_price(pool: sqlx::PgPool) {
    let masters = |name: &str| card(name).set("cmm", "Masters");
    seed_cards(
        &pool,
        &[
            masters("Nonfoil")
                .collector_number("1")
                .usd("5.00")
                .usd_finished(Some("80.00"), Some("90.00")),
            masters("Foil")
                .collector_number("2")
                .usd_finished(Some("9.00"), Some("1.00")),
            masters("Etched")
                .collector_number("3")
                .usd_finished(None, Some("7.00")),
        ],
    )
    .await;
    sqlx::query(
        "UPDATE scryfall_data SET prices = prices || jsonb_build_object('eur', prices->'usd', \
         'eur_foil', prices->'usd_foil', 'eur_etched', prices->'usd_etched')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("REFRESH MATERIALIZED VIEW latest_cards")
        .execute(&pool)
        .await
        .unwrap();
    let repo = Postgres::from_pool(pool);
    for sets in [json!(["Masters"]), Value::Null] {
        for order_by in ["PriceUsd", "PriceEur"] {
            let criteria = json!({
                "set_equals_any": sets, "order_by": order_by, "direction": "descending",
            });
            let names: Vec<String> = shown(&repo, &criteria)
                .await
                .into_iter()
                .map(|(name, _)| name)
                .collect();
            assert_eq!(names, ["Foil", "Etched", "Nonfoil"], "{criteria}");
        }
    }
}

#[sqlx::test]
async fn cards_that_tie_in_the_picked_set_go_by_name(pool: sqlx::PgPool) {
    let names = ["Cog", "Axe", "Eel", "Bow", "Dog"];
    let cards: Vec<_> = names
        .iter()
        .map(|name| card(name).set("cmm", "Masters").rarity("rare"))
        .collect();
    seed_cards(&pool, &cards).await;
    let repo = Postgres::from_pool(pool);
    // No card has a price, and all share a rarity and a date.
    for order_by in ["PriceUsd", "Rarity", "ReleasedAt"] {
        for direction in ["descending", "ascending"] {
            let criteria = json!({
                "set_equals_any": ["Masters"], "order_by": order_by, "direction": direction,
            });
            let got: Vec<String> = shown(&repo, &criteria)
                .await
                .into_iter()
                .map(|(name, _)| name)
                .collect();
            assert_eq!(got, ["Axe", "Bow", "Cog", "Dog", "Eel"], "{criteria}");
        }
    }
}

#[sqlx::test]
async fn a_promo_sort_reads_the_promo_printing(pool: sqlx::PgPool) {
    let one = Some(Uuid::from_u128(0x0e1));
    let two = Some(Uuid::from_u128(0x0e2));
    let three = Some(Uuid::from_u128(0x0e3));
    seed_cards(
        &pool,
        &[
            // By the default printings the order is One, Two, Three; by the promos, Two, One.
            card("One")
                .oracle(one)
                .collector_number("1")
                .rarity("mythic")
                .usd("50.00"),
            card("One")
                .oracle(one)
                .collector_number("10")
                .rarity("common")
                .usd_finished(Some("1.00"), None)
                .promo(true),
            card("Two")
                .oracle(two)
                .collector_number("2")
                .rarity("rare")
                .usd("20.00"),
            card("Two")
                .oracle(two)
                .collector_number("20")
                .rarity("mythic")
                .usd("30.00")
                .promo(true),
            // No price on its promo.
            card("Three")
                .oracle(three)
                .collector_number("3")
                .rarity("common")
                .usd("10.00"),
            card("Three")
                .oracle(three)
                .collector_number("30")
                .rarity("rare")
                .promo(true),
        ],
    )
    .await;
    for (number, year) in [
        ("1", 2023),
        ("10", 2010),
        ("2", 2022),
        ("20", 2012),
        ("3", 2021),
        ("30", 2011),
    ] {
        sqlx::query(
            "UPDATE scryfall_data SET released_at = make_date($2, 1, 1) \
             WHERE collector_number = $1",
        )
        .bind(number)
        .bind(year)
        .execute(&pool)
        .await
        .unwrap();
    }
    sqlx::query("REFRESH MATERIALIZED VIEW latest_cards")
        .execute(&pool)
        .await
        .unwrap();
    let repo = Postgres::from_pool(pool);
    let cases: [(&str, &[(&str, &str)]); 3] = [
        ("PriceUsd", &[("Two", "20"), ("One", "10")]),
        ("Rarity", &[("Two", "20"), ("Three", "30"), ("One", "10")]),
        (
            "ReleasedAt",
            &[("Two", "20"), ("Three", "30"), ("One", "10")],
        ),
    ];
    for (order_by, expected) in cases {
        let mut expected: Vec<(String, String)> = expected
            .iter()
            .map(|(name, number)| ((*name).to_owned(), (*number).to_owned()))
            .collect();
        for direction in ["descending", "ascending"] {
            let criteria = json!({ "promo": true, "order_by": order_by, "direction": direction });
            assert_eq!(shown(&repo, &criteria).await, expected, "{criteria}");
            expected.reverse();
        }
    }
}
