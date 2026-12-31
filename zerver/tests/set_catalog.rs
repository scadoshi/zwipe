//! The set catalog: zervice's set sync into `sets`, the public catalog endpoint over it, and the
//! card search's Collector number sort that a set's page uses.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    reason = "a test: helpers outside #[test] fns unwrap, and a panic is the failure report"
)]

mod common;

use axum::http::StatusCode;
use chrono::{Days, NaiveDate, Utc};
use common::{TestApp, card, seed_cards};
use serde_json::{Value, json};
use uuid::Uuid;
use zwipe::domain::card::models::set_sync::MIN_WHOLE_SET_LIST;
use zwipe::domain::card::ports::CardService;
use zwipe::domain::card::services::Service;
use zwipe::inbound::external::scryfall::sets::{ScryfallSet, SetSource};
use zwipe::outbound::sqlx::postgres::Postgres;
use zwipe_core::domain::card::search_card::card_filter::CardSortKey;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::http::paths::{GET_SET_CATALOG_ROUTE, SEARCH_CARDS_ROUTE, set_cards_route};

/// A fixed set list standing in for Scryfall's.
struct FixedSets(Vec<ScryfallSet>);

impl SetSource for FixedSets {
    fn fetch_sets(&self) -> impl Future<Output = anyhow::Result<Vec<ScryfallSet>>> + Send {
        std::future::ready(Ok(self.0.clone()))
    }
}

/// A set as Scryfall would list it.
fn set(code: &str, name: &str, set_type: &str, released_at: Option<NaiveDate>) -> ScryfallSet {
    ScryfallSet {
        id: Uuid::new_v4(),
        code: code.to_string(),
        name: name.to_string(),
        set_type: set_type.to_string(),
        released_at,
        card_count: 0,
        icon_svg_uri: format!("https://svgs.scryfall.io/sets/{code}.svg"),
        parent_set_code: None,
        digital: false,
    }
}

/// `sets` padded with empty, long-released filler sets up to a whole list's length.
fn whole(mut sets: Vec<ScryfallSet>) -> FixedSets {
    let old = NaiveDate::from_ymd_opt(1995, 1, 1);
    for n in sets.len()..MIN_WHOLE_SET_LIST {
        sets.push(set(&format!("f{n}"), &format!("Filler {n}"), "promo", old));
    }
    FixedSets(sets)
}

fn day(y: i32, m: u32, d: u32) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(y, m, d)
}

/// The catalog's codes in order, and the whole catalog.
async fn catalog(app: &TestApp) -> (Vec<String>, Vec<Value>) {
    let (status, body) = app.get(GET_SET_CATALOG_ROUTE, None).await;
    assert_eq!(status, StatusCode::OK, "catalog: {body}");
    let sets = body.as_array().unwrap().clone();
    let codes = sets
        .iter()
        .map(|s| s["code"].as_str().unwrap().to_string())
        .collect();
    (codes, sets)
}

#[sqlx::test]
async fn the_catalog_lists_searchable_sets_previews_first_then_newest(pool: sqlx::PgPool) {
    let bolt = Uuid::new_v4();
    seed_cards(
        &pool,
        &[
            card("Lightning Bolt")
                .with_ids(Uuid::new_v4(), Some(bolt))
                .set("lea", "Limited Edition Alpha"),
            card("Lightning Bolt")
                .with_ids(Uuid::new_v4(), Some(bolt))
                .set("m10", "Magic 2010"),
            card("Serra Angel").set("m10", "Magic 2010"),
            card("Goblin Token").set("tm10", "Magic 2010 Tokens"),
            card("Preview Card").set("nxt", "Next Set"),
        ],
    )
    .await;
    let soon = Utc::now().date_naive().checked_add_days(Days::new(30));
    let sets = whole(vec![
        set("lea", "Limited Edition Alpha", "core", day(1993, 8, 5)),
        set("m10", "Magic 2010", "core", day(2009, 7, 17)),
        set("tm10", "Magic 2010 Tokens", "token", day(2009, 7, 17)),
        set(
            "wc97",
            "World Championship Decks 1997",
            "memorabilia",
            day(1997, 8, 13),
        ),
        set("nxt", "Next Set", "expansion", soon),
        set(
            "far",
            "Far Set",
            "expansion",
            soon.and_then(|d| d.checked_add_days(Days::new(60))),
        ),
    ]);
    let service = Service::new(Postgres::from_pool(pool.clone()));
    let first = service.sync_sets(&sets).await.unwrap();
    assert_eq!(first.upserted, u64::try_from(MIN_WHOLE_SET_LIST).unwrap());
    assert_eq!(first.deleted, 0);

    let app = TestApp::new(pool.clone());
    let (codes, body) = catalog(&app).await;
    assert_eq!(
        codes,
        vec!["far", "nxt", "m10", "lea"],
        "previews first (later first), then newest; token, memorabilia and empty sets left out"
    );
    let count = |code: &str| {
        body.iter().find(|s| s["code"] == code).unwrap()["card_count"]
            .as_u64()
            .unwrap()
    };
    assert_eq!(count("m10"), 2, "distinct cards, as search counts them");
    assert_eq!(count("lea"), 1);
    assert_eq!(count("nxt"), 1, "a preview counts the cards it has so far");
    assert_eq!(
        count("far"),
        0,
        "a set still to come stays in with no cards"
    );
    assert_eq!(body[0]["previewing"], true);
    assert_eq!(body[2]["previewing"], false);
    assert_eq!(body[2]["released_at"], "2009-07-17");
    assert_eq!(
        body[2]["icon_svg_uri"],
        "https://svgs.scryfall.io/sets/m10.svg"
    );

    // A second run with nothing new writes nothing; a set Scryfall drops is deleted.
    let again = service.sync_sets(&sets).await.unwrap();
    assert_eq!((again.upserted, again.deleted, again.recounted), (0, 0, 0));
    let mut fewer = sets.0.clone();
    fewer.retain(|s| s.code != "far");
    fewer.push(set("f999", "Filler 999", "promo", day(1995, 1, 1)));
    let dropped = service.sync_sets(&FixedSets(fewer)).await.unwrap();
    assert_eq!(dropped.deleted, 1);
    let (codes, _) = catalog(&app).await;
    assert_eq!(codes, vec!["nxt", "m10", "lea"]);
}

#[sqlx::test]
async fn a_short_set_list_is_refused_before_any_write(pool: sqlx::PgPool) {
    let service = Service::new(Postgres::from_pool(pool.clone()));
    let short = FixedSets(vec![set("m10", "Magic 2010", "core", day(2009, 7, 17))]);
    assert!(service.sync_sets(&short).await.is_err());
    let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM sets")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, 0);
}

/// Each result's name and shown collector number.
fn numbered(results: &Value) -> Vec<(String, String)> {
    results
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let data = &c["scryfall_data"];
            (
                data["name"].as_str().unwrap().to_string(),
                data["collector_number"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[sqlx::test]
async fn a_set_sorted_by_collector_number_reads_in_set_order(pool: sqlx::PgPool) {
    let angel = Uuid::new_v4();
    seed_cards(
        &pool,
        &[
            card("Zombie")
                .set("m10", "Magic 2010")
                .collector_number("100"),
            card("Bear").set("m10", "Magic 2010").collector_number("9"),
            // Two printings in the set: the card sorts and shows as its lowest number.
            card("Angel")
                .with_ids(Uuid::new_v4(), Some(angel))
                .set("m10", "Magic 2010")
                .collector_number("300"),
            card("Angel")
                .with_ids(Uuid::new_v4(), Some(angel))
                .set("m10", "Magic 2010")
                .collector_number("12"),
            // A reprint elsewhere with a lower number never decides the order.
            card("Angel")
                .with_ids(Uuid::new_v4(), Some(angel))
                .set("lea", "Limited Edition Alpha")
                .collector_number("1"),
            card("Elf").set("m10", "Magic 2010").collector_number("12a"),
        ],
    )
    .await;
    let app = TestApp::new(pool);
    let (token, _) = app.register_verified("set_sorter").await;
    let search = |direction: &'static str| {
        json!({
            "set_equals_any": ["Magic 2010"],
            "order_by": "CollectorNumber",
            "direction": direction,
        })
    };
    let (status, results) = app
        .post(SEARCH_CARDS_ROUTE, search("ascending"), Some(&token))
        .await;
    assert_eq!(status, StatusCode::OK, "search: {results}");
    let want: Vec<(String, String)> = [
        ("Bear", "9"),
        ("Angel", "12"),
        ("Elf", "12a"),
        ("Zombie", "100"),
    ]
    .iter()
    .map(|(n, c)| ((*n).to_string(), (*c).to_string()))
    .collect();
    assert_eq!(numbered(&results), want);

    let (_, results) = app
        .post(SEARCH_CARDS_ROUTE, search("descending"), Some(&token))
        .await;
    let names: Vec<String> = numbered(&results).into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, vec!["Zombie", "Elf", "Angel", "Bear"]);
}

#[sqlx::test]
async fn a_sets_cards_page_signed_out_held_to_that_set(pool: sqlx::PgPool) {
    seed_cards(
        &pool,
        &[
            card("Zombie")
                .set("m10", "Magic 2010")
                .collector_number("100"),
            card("Bear").set("m10", "Magic 2010").collector_number("9"),
            card("Painted Adept")
                .layout("art_series")
                .set("m10", "Magic 2010")
                .collector_number("50"),
            card("Mox")
                .set("lea", "Limited Edition Alpha")
                .collector_number("1"),
        ],
    )
    .await;
    let sets = whole(vec![
        set("lea", "Limited Edition Alpha", "core", day(1993, 8, 5)),
        set("m10", "Magic 2010", "core", day(2009, 7, 17)),
    ]);
    let service = Service::new(Postgres::from_pool(pool.clone()));
    service.sync_sets(&sets).await.unwrap();
    let app = TestApp::new(pool);
    let (_, catalog_body) = catalog(&app).await;
    let m10_count = catalog_body.iter().find(|s| s["code"] == "m10").unwrap()["card_count"].clone();
    // The page's query: the default filters, held to the set, in collector order.
    let query = |names: Value| {
        let names: Vec<String> = serde_json::from_value(names).unwrap();
        let mut filter = CardQueryBuilder::default();
        filter
            .set_set_equals_any(names)
            .set_sort(CardSortKey::CollectorNumber);
        serde_json::to_value(filter.build().unwrap()).unwrap()
    };

    let (status, results) = app
        .post(&set_cards_route("M10"), query(json!(["Magic 2010"])), None)
        .await;
    assert_eq!(status, StatusCode::OK, "set cards: {results}");
    let names: Vec<String> = numbered(&results).into_iter().map(|(n, _)| n).collect();
    assert_eq!(
        names,
        vec!["Bear", "Zombie"],
        "collector order, no token, no hidden layout, any case"
    );
    assert_eq!(
        m10_count,
        json!(names.len()),
        "the catalog counts what the page shows, not the layout search hides"
    );

    let (status, _) = app
        .post(
            &set_cards_route("m10"),
            query(json!(["Limited Edition Alpha"])),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "another set");
    let (status, _) = app
        .post(
            &set_cards_route("m10"),
            json!({ "name_contains": "o" }),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "no set filter");
    let (status, _) = app
        .post(&set_cards_route("zzz"), query(json!(["Magic 2010"])), None)
        .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "a code the catalog doesn't hold"
    );
}

#[sqlx::test]
async fn a_visitor_pages_two_large_sets_in_a_row_without_a_429(pool: sqlx::PgPool) {
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};
    use std::time::Duration;

    use axum::http::Method;
    use zwipe::inbound::http::rate_limits::RateLimits;

    seed_cards(&pool, &[card("Bear").set("m10", "Magic 2010")]).await;
    let sets = whole(vec![set("m10", "Magic 2010", "core", day(2009, 7, 17))]);
    let service = Service::new(Postgres::from_pool(pool.clone()));
    service.sync_sets(&sets).await.unwrap();
    // No refill while the test runs: only the burst carries the pages.
    let app = TestApp::with_limits(
        pool,
        &RateLimits::default().with_every_period(Duration::from_secs(3600)),
    );
    let visitor = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 9)), 50003);
    let mut filter = CardQueryBuilder::default();
    filter.set_set_equals_any(vec!["Magic 2010".to_owned()]);
    let query = serde_json::to_value(filter.build().unwrap()).unwrap();
    // A 400-card set is 16 pages of 25, and a second one follows it.
    for page in 1..=32 {
        let (status, body) = app
            .send_from(
                visitor,
                Method::POST,
                &set_cards_route("m10"),
                Some(query.clone()),
                None,
            )
            .await;
        assert_eq!(status, StatusCode::OK, "page {page}: {body}");
    }
}
