//! `POST /api/commander/deal`: one page of the merged commander ranking over every commander a
//! filter matches. Popularity orders it for a user with nothing to go on, a filter outside the
//! user's colors still answers, the user's led commanders, maybeboard, dismissals and the
//! request's own exclusions stay out, pages split one order, a saved commander lifts its
//! neighbors, and one identity past its first few sorts after the rest. A filter's sort orders
//! the page instead, by its key and direction, paging on through what it dealt.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a test: helpers outside #[test] fns unwrap and index, and a panic is the failure report"
)]

mod common;

use axum::http::StatusCode;
use common::{CardFixture, TestApp, card, seed_cards};
use serde_json::{Value, json};
use uuid::Uuid;
use zwipe_core::domain::card::scryfall_data::colors::{Color, Colors};
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::{CardSortKey, SortDirection};
use zwipe_core::http::paths::{
    COMMANDER_DEAL_ROUTE, COMMANDER_DISMISSALS_ROUTE, add_commander_maybeboard_card_route,
    deck_route,
};

/// A commander-legal legendary creature of color identity `identity`, ranked `rank` on EDHREC.
fn commander(name: &str, identity: &str, rank: i32) -> CardFixture {
    card(name)
        .mono(identity)
        .type_line("Legendary Creature — Human")
        .commander_legal()
        .edhrec_rank(rank)
}

/// Writes one commander's precomputed tag profile, as the synergy worker does.
async fn seed_profile(pool: &sqlx::PgPool, oracle_id: Uuid, profile: Value) {
    sqlx::query("INSERT INTO commander_tag_profiles (oracle_id, profile) VALUES ($1, $2)")
        .bind(oracle_id)
        .bind(sqlx::types::Json(profile))
        .execute(pool)
        .await
        .unwrap();
}

/// A signed-in, verified user named `name`.
async fn user(app: &TestApp, name: &str) -> String {
    let (token, _) = app.register_verified(name).await;
    token
}

/// One deal page for `body`, with its status checked.
async fn deal(app: &TestApp, token: &str, body: Value) -> Value {
    let (status, page) = app.post(COMMANDER_DEAL_ROUTE, body, Some(token)).await;
    assert_eq!(status, StatusCode::OK, "deal: {page}");
    page
}

/// The page's commander names, in order.
fn names(page: &Value) -> Vec<String> {
    page["suggestions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            s["card"]["scryfall_data"]["name"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect()
}

/// A filter of exactly `colors` as the color identity.
fn identity_filter(colors: &[Color]) -> Value {
    let mut filter = CardQueryBuilder::default();
    filter.set_color_identity_equals(Colors::from(colors.to_vec()));
    serde_json::to_value(filter.build().unwrap()).unwrap()
}

#[sqlx::test]
async fn a_user_with_nothing_to_go_on_gets_popularity_order_and_only_commanders(
    pool: sqlx::PgPool,
) {
    let app = TestApp::new(pool.clone());
    let token = user(&app, "fresh").await;
    seed_cards(
        &pool,
        &[
            commander("Third", "W", 300),
            commander("First", "U", 100),
            commander("Second", "B", 200),
            card("Not A Commander").mono("R").edhrec_rank(1),
        ],
    )
    .await;

    let page = deal(&app, &token, json!({})).await;
    assert_eq!(names(&page), ["First", "Second", "Third"]);
    assert_eq!(page["ranked_by"], "popularity");
}

#[sqlx::test]
async fn a_filter_outside_the_user_s_colors_still_answers(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let token = user(&app, "redplayer").await;
    let leader = commander("Red Leader", "R", 10);
    let leader_id = leader.id();
    seed_cards(
        &pool,
        &[
            leader,
            commander("Red Peer", "R", 20),
            commander("Esper Lord", "WUB", 900),
        ],
    )
    .await;
    let deck_id: Uuid = app.create_deck(&token, "Red", "commander").await;
    let (status, body) = app
        .patch(
            &deck_route(deck_id),
            json!({ "commander_id": leader_id.to_string() }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "set commander: {body}");

    let page = deal(
        &app,
        &token,
        json!({ "filter": identity_filter(&[Color::White, Color::Blue, Color::Black]) }),
    )
    .await;
    assert_eq!(names(&page), ["Esper Lord"]);
}

#[sqlx::test]
async fn led_saved_dismissed_and_dealt_commanders_stay_out(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let token = user(&app, "excluder").await;
    let led = commander("Led", "W", 1);
    let saved = commander("Saved", "U", 2);
    let dismissed = commander("Dismissed", "B", 3);
    let dealt = commander("Dealt", "R", 4);
    let open = commander("Open", "G", 5);
    let (led_id, saved_oid, dismissed_oid, dealt_oid) = (
        led.id(),
        saved.oracle_id().unwrap(),
        dismissed.oracle_id().unwrap(),
        dealt.oracle_id().unwrap(),
    );
    seed_cards(&pool, &[led, saved, dismissed, dealt, open]).await;
    let deck_id: Uuid = app.create_deck(&token, "Led", "commander").await;
    let (status, body) = app
        .patch(
            &deck_route(deck_id),
            json!({ "commander_id": led_id.to_string() }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "set commander: {body}");
    let (status, body) = app
        .post(
            &add_commander_maybeboard_card_route(saved_oid),
            json!({}),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "maybeboard: {body}");
    let (status, body) = app
        .post(
            COMMANDER_DISMISSALS_ROUTE,
            json!({ "oracle_id": dismissed_oid }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "dismiss: {body}");

    let suggested = deal(&app, &token, json!({ "exclude": [dealt_oid] })).await;
    assert_eq!(
        names(&suggested),
        ["Open"],
        "Suggested leaves the maybeboard out"
    );
    let deck_creation = deal(
        &app,
        &token,
        json!({ "exclude": [dealt_oid], "keep_maybeboard": true }),
    )
    .await;
    assert_eq!(
        names(&deck_creation),
        ["Saved", "Open"],
        "deck creation keeps the maybeboard; leads, dismissals and dealt ids stay out"
    );
}

#[sqlx::test]
async fn pages_split_one_order_without_overlap(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let token = user(&app, "pager").await;
    let identities = ["W", "U", "B", "R", "G", "WU", "UB"];
    let cards: Vec<CardFixture> = identities
        .iter()
        .zip(1..)
        .map(|(identity, rank)| commander(&format!("C{rank}"), identity, rank))
        .collect();
    seed_cards(&pool, &cards).await;

    let whole = names(&deal(&app, &token, json!({ "limit": 7 })).await);
    let mut paged = Vec::new();
    for offset in [0, 3, 6] {
        paged.extend(names(
            &deal(&app, &token, json!({ "offset": offset, "limit": 3 })).await,
        ));
    }
    assert_eq!(paged, whole, "three pages are the whole list in order");
    assert_eq!(whole.len(), 7);
}

#[sqlx::test]
async fn a_saved_commander_lifts_its_neighbors_over_fame(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let token = user(&app, "saver").await;
    let saved = commander("Saved Tokens", "W", 500);
    let neighbor = commander("Token Neighbor", "G", 400);
    let famous = commander("Famous Stranger", "U", 1);
    let (saved_oid, neighbor_oid, famous_oid) = (
        saved.oracle_id().unwrap(),
        neighbor.oracle_id().unwrap(),
        famous.oracle_id().unwrap(),
    );
    seed_cards(&pool, &[saved, neighbor, famous]).await;
    seed_profile(&pool, saved_oid, json!({ "tokens": 1.0 })).await;
    seed_profile(&pool, neighbor_oid, json!({ "tokens": 1.0 })).await;
    seed_profile(&pool, famous_oid, json!({ "lifegain": 1.0 })).await;

    let before = deal(&app, &token, json!({})).await;
    assert_eq!(
        names(&before).first().map(String::as_str),
        Some("Famous Stranger")
    );
    assert_eq!(before["ranked_by"], "popularity");

    let (status, body) = app
        .post(
            &add_commander_maybeboard_card_route(saved_oid),
            json!({}),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "maybeboard: {body}");
    let after = deal(&app, &token, json!({})).await;
    assert_eq!(names(&after), ["Token Neighbor", "Famous Stranger"]);
    assert_eq!(
        after["ranked_by"], "playstyle",
        "a saved profile is something to go on"
    );
}

#[sqlx::test]
async fn one_identity_past_its_first_four_sorts_after_the_rest_unless_filtered_to_it(
    pool: sqlx::PgPool,
) {
    let app = TestApp::new(pool.clone());
    let token = user(&app, "spreader").await;
    let mut cards: Vec<CardFixture> = (1..=6)
        .map(|rank| commander(&format!("Red {rank}"), "R", rank))
        .collect();
    cards.push(commander("Green", "G", 100));
    seed_cards(&pool, &cards).await;

    let spread = names(&deal(&app, &token, json!({ "limit": 7 })).await);
    assert_eq!(
        spread,
        [
            "Red 1", "Red 2", "Red 3", "Red 4", "Green", "Red 5", "Red 6"
        ]
    );
    let only_red = names(
        &deal(
            &app,
            &token,
            json!({ "limit": 7, "filter": identity_filter(&[Color::Red]) }),
        )
        .await,
    );
    assert_eq!(
        only_red,
        ["Red 1", "Red 2", "Red 3", "Red 4", "Red 5", "Red 6"],
        "a named identity has nothing to spread across"
    );
}

#[sqlx::test]
async fn played_colors_break_a_tie_and_saved_colors_count_toward_a_save_s_fit(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let token = user(&app, "colorful").await;
    let leader = commander("Red Leader", "R", 1);
    let leader_id = leader.id();
    let saved = commander("Saved Green", "G", 2);
    let saved_oid = saved.oracle_id().unwrap();
    seed_cards(
        &pool,
        &[
            leader,
            saved,
            commander("Blue Peer", "U", 50),
            commander("Red Peer", "R", 50),
            commander("Green Peer", "G", 50),
            commander("Black Peer", "B", 50),
        ],
    )
    .await;
    let deck_id: Uuid = app.create_deck(&token, "Red", "commander").await;
    let (status, body) = app
        .patch(
            &deck_route(deck_id),
            json!({ "commander_id": leader_id.to_string() }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "set commander: {body}");
    let (status, body) = app
        .post(
            &add_commander_maybeboard_card_route(saved_oid),
            json!({}),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "maybeboard: {body}");

    let mut dealt = names(&deal(&app, &token, json!({})).await);
    assert_eq!(
        dealt.get(..2),
        Some(&["Red Peer".to_owned(), "Green Peer".to_owned()][..]),
        "the deck's red leads, then the saved commander's green"
    );
    let mut tied = dealt.split_off(2);
    tied.sort();
    assert_eq!(
        tied,
        ["Black Peer", "Blue Peer"],
        "the rest tie on popularity"
    );
}

/// A filter that only sorts: `key` in `direction`, with nothing narrowing it.
fn sort_filter(key: CardSortKey, direction: SortDirection) -> Value {
    let mut filter = CardQueryBuilder::default();
    filter.set_is_token(false);
    filter.set_sort(key);
    filter.set_direction(direction);
    serde_json::to_value(filter.build().unwrap()).unwrap()
}

/// Four commanders that order differently under every sort, and a fifth with no price.
fn sortable() -> Vec<CardFixture> {
    vec![
        commander("Bravo", "W", 300)
            .cmc(2.0)
            .power("5")
            .toughness("1")
            .rarity("uncommon")
            .usd("9.00")
            .eur("1.00"),
        commander("Delta", "U", 100)
            .cmc(4.0)
            .power("1")
            .toughness("4")
            .rarity("common")
            .usd("0.50")
            .eur("7.00"),
        commander("Alpha", "B", 400)
            .cmc(3.0)
            .power("3")
            .toughness("2")
            .rarity("rare")
            .usd("20.00")
            .eur("3.00"),
        commander("Charlie", "R", 200)
            .cmc(1.0)
            .power("2")
            .toughness("5")
            .rarity("mythic")
            .usd("3.25")
            .eur("2.00"),
        commander("Echo", "G", 500)
            .cmc(5.0)
            .power("4")
            .toughness("3")
            .rarity("rare"),
    ]
}

#[sqlx::test]
async fn each_sort_orders_a_page_as_asked(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let token = user(&app, "sorter").await;
    seed_cards(&pool, &sortable()).await;

    let cases: [(CardSortKey, SortDirection, &[&str]); 12] = [
        (
            CardSortKey::Name,
            SortDirection::Ascending,
            &["Alpha", "Bravo", "Charlie", "Delta", "Echo"],
        ),
        (
            CardSortKey::Name,
            SortDirection::Descending,
            &["Echo", "Delta", "Charlie", "Bravo", "Alpha"],
        ),
        (
            CardSortKey::Cmc,
            SortDirection::Ascending,
            &["Charlie", "Bravo", "Alpha", "Delta", "Echo"],
        ),
        (
            CardSortKey::Power,
            SortDirection::Descending,
            &["Bravo", "Echo", "Alpha", "Charlie", "Delta"],
        ),
        (
            CardSortKey::PriceUsd,
            SortDirection::Descending,
            &["Alpha", "Bravo", "Charlie", "Delta"],
        ),
        (
            CardSortKey::PriceUsd,
            SortDirection::Ascending,
            &["Delta", "Charlie", "Bravo", "Alpha"],
        ),
        (
            CardSortKey::EdhrecRank,
            SortDirection::Descending,
            &["Echo", "Alpha", "Bravo", "Charlie", "Delta"],
        ),
        (
            CardSortKey::Toughness,
            SortDirection::Ascending,
            &["Bravo", "Alpha", "Echo", "Delta", "Charlie"],
        ),
        // By rank, not by letter: common, uncommon, rare, mythic; ties by name.
        (
            CardSortKey::Rarity,
            SortDirection::Ascending,
            &["Delta", "Bravo", "Alpha", "Echo", "Charlie"],
        ),
        (
            CardSortKey::Rarity,
            SortDirection::Descending,
            &["Charlie", "Alpha", "Echo", "Bravo", "Delta"],
        ),
        (
            CardSortKey::PriceEur,
            SortDirection::Descending,
            &["Delta", "Alpha", "Charlie", "Bravo"],
        ),
        (
            CardSortKey::BestMatch,
            SortDirection::Descending,
            &["Delta", "Charlie", "Bravo", "Alpha", "Echo"],
        ),
    ];
    for (key, direction, want) in cases {
        let page = deal(
            &app,
            &token,
            json!({ "limit": 10, "filter": sort_filter(key, direction) }),
        )
        .await;
        assert_eq!(names(&page), want, "{key:?} {direction:?}");
    }
}

#[sqlx::test]
async fn a_deal_with_no_sort_keeps_popularity_order(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let token = user(&app, "unsorted").await;
    seed_cards(&pool, &sortable()).await;

    let mut filter = CardQueryBuilder::default();
    filter.set_legalities_contains_all(vec!["commander".to_owned()]);
    let filter = serde_json::to_value(filter.build().unwrap()).unwrap();
    let page = deal(&app, &token, json!({ "limit": 10, "filter": filter })).await;
    assert_eq!(
        names(&page),
        ["Delta", "Charlie", "Bravo", "Alpha", "Echo"],
        "popularity, most played first"
    );
}

#[sqlx::test]
async fn a_sorted_deal_pages_by_what_it_dealt_and_spreads_no_identity(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let token = user(&app, "sortpager").await;
    let cards: Vec<CardFixture> = (1..=6)
        .map(|n| commander(&format!("Red {n}"), "R", 10_i32.saturating_sub(n)).cmc(f64::from(n)))
        .chain([commander("Green", "G", 100).cmc(7.0)])
        .collect();
    let ids: Vec<(String, Uuid)> = cards
        .iter()
        .map(|c| (c.name().to_owned(), c.oracle_id().unwrap()))
        .collect();
    seed_cards(&pool, &cards).await;
    let by_cmc = sort_filter(CardSortKey::Cmc, SortDirection::Ascending);

    let first = names(&deal(&app, &token, json!({ "limit": 5, "filter": by_cmc })).await);
    assert_eq!(
        first,
        ["Red 1", "Red 2", "Red 3", "Red 4", "Red 5"],
        "a sort is the order, with no identity cap"
    );
    let dealt: Vec<String> = ids
        .iter()
        .filter(|(name, _)| first.contains(name))
        .map(|(_, id)| id.to_string())
        .collect();
    let next = names(
        &deal(
            &app,
            &token,
            json!({ "limit": 5, "filter": by_cmc, "exclude": dealt }),
        )
        .await,
    );
    assert_eq!(
        next,
        ["Red 6", "Green"],
        "the next page carries on the sort"
    );
}

#[sqlx::test]
async fn a_partner_already_led_stays_out(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let token = user(&app, "partnered").await;
    let (first, second) = (commander("First", "W", 1), commander("Second", "U", 2));
    let (first_id, second_id) = (first.id(), second.id());
    seed_cards(&pool, &[first, second, commander("Open", "G", 3)]).await;
    let deck_id: Uuid = app.create_deck(&token, "Pair", "commander").await;
    sqlx::query("UPDATE decks SET commander_id = $1, partner_commander_id = $2 WHERE id = $3")
        .bind(first_id)
        .bind(second_id)
        .bind(deck_id)
        .execute(&pool)
        .await
        .unwrap();

    let page = deal(&app, &token, json!({})).await;
    assert_eq!(names(&page), ["Open"], "{page}");
}

#[sqlx::test]
async fn a_deal_with_a_set_shows_the_printing_in_it(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let token = user(&app, "collector").await;
    let queen = || commander("Queen", "W", 1).oracle(Some(Uuid::from_u128(0x602)));
    seed_cards(
        &pool,
        &[
            // Among equal printings the default is the lowest collector number.
            queen().set("oth", "Other").collector_number("1"),
            queen().set("cmm", "Masters").collector_number("30"),
            queen()
                .set("prm", "Promos")
                .collector_number("40")
                .promo(true),
        ],
    )
    .await;
    let cases = [
        (json!({}), "1"),
        (json!({ "filter": { "set_equals_any": ["Masters"] } }), "30"),
        (json!({ "filter": { "promo": true } }), "40"),
    ];
    for (body, number) in cases {
        let page = deal(&app, &token, body.clone()).await;
        assert_eq!(names(&page), ["Queen"], "{body}");
        assert_eq!(
            page["suggestions"][0]["card"]["scryfall_data"]["collector_number"], number,
            "{body}"
        );
    }
}

#[sqlx::test]
async fn a_sorted_deal_with_a_set_goes_by_the_printing_in_it(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let token = user(&app, "setsorter").await;
    let king = || commander("King", "W", 1).oracle(Some(Uuid::from_u128(0x1)));
    let queen = || commander("Queen", "U", 2).oracle(Some(Uuid::from_u128(0x2)));
    let squire = || commander("Squire", "G", 3).oracle(Some(Uuid::from_u128(0x3)));
    seed_cards(
        &pool,
        &[
            king()
                .set("oth", "Other")
                .collector_number("1")
                .rarity("common")
                .usd("1.00"),
            king()
                .set("cmm", "Masters")
                .collector_number("30")
                .rarity("mythic")
                .usd("9.00"),
            queen()
                .set("oth", "Other")
                .collector_number("2")
                .rarity("rare")
                .usd("5.00"),
            queen()
                .set("cmm", "Masters")
                .collector_number("31")
                .rarity("uncommon")
                .usd("2.00"),
            // No price in the picked set, only elsewhere.
            squire()
                .set("oth", "Other")
                .collector_number("3")
                .rarity("mythic")
                .usd("7.00"),
            squire()
                .set("cmm", "Masters")
                .collector_number("32")
                .rarity("common"),
        ],
    )
    .await;
    // The default printing is a card's newest, so never the one in the picked set.
    for (number, year) in [
        ("1", 2021),
        ("30", 2020),
        ("2", 2022),
        ("31", 2019),
        ("3", 2023),
        ("32", 2018),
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
    // Highest first, by the picked set's printing and then by the default one.
    let cases: [(CardSortKey, &[&str], &[&str]); 3] = [
        (
            CardSortKey::PriceUsd,
            &["King", "Queen", "Squire"],
            &["Squire", "Queen", "King"],
        ),
        (
            CardSortKey::Rarity,
            &["King", "Queen", "Squire"],
            &["Squire", "Queen", "King"],
        ),
        (
            CardSortKey::ReleasedAt,
            &["King", "Queen", "Squire"],
            &["Squire", "Queen", "King"],
        ),
    ];
    for (key, in_set, in_any) in cases {
        for (sets, expected) in [(json!(["Masters"]), in_set), (Value::Null, in_any)] {
            for direction in [SortDirection::Descending, SortDirection::Ascending] {
                let mut filter = sort_filter(key, direction);
                filter["set_equals_any"] = sets.clone();
                let mut expected = expected.to_vec();
                if direction == SortDirection::Ascending {
                    expected.reverse();
                    // Squire has no price in the set, so it comes last in both directions.
                    if key == CardSortKey::PriceUsd && !sets.is_null() {
                        expected.rotate_left(1);
                    }
                }
                let page = deal(&app, &token, json!({ "filter": filter })).await;
                assert_eq!(names(&page), expected, "{filter}");
            }
        }
    }
}
