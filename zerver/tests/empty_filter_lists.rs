//! An empty list in a card filter on every route that takes one: none may fail, and in the lists
//! whose SQL has a term per item an empty one filters nothing, as if the field were left out.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a test: helpers outside #[test] fns unwrap and index, and a panic is the failure report"
)]

mod common;

use std::time::Duration;

use axum::http::StatusCode;
use common::{TestApp, card, seed_cards};
use serde_json::{Value, json};
use zwipe::inbound::http::rate_limits::RateLimits;
use zwipe_core::http::paths::{
    COMMANDER_DEAL_ROUTE, SEARCH_CARDS_ROUTE, SEARCH_COMMANDERS_ROUTE, search_deck_cards_route,
};

/// The lists whose SQL has a term per item.
const TERM_PER_ITEM: [&str; 8] = [
    "legalities_contains_any",
    "legalities_contains_all",
    "type_line_contains_any",
    "type_line_excludes_any",
    "card_type_contains_any",
    "card_type_excludes_any",
    "oracle_text_contains_any",
    "oracle_text_excludes_any",
];

/// Every other list a filter takes.
const OTHER_LISTS: [&str; 23] = [
    "type_line_contains_all",
    "card_type_contains_all",
    "oracle_text_contains_all",
    "keywords_contains_any",
    "keywords_contains_all",
    "keywords_excludes",
    "produced_mana_contains_any",
    "produced_mana_contains_all",
    "produced_mana_excludes",
    "color_identity_within",
    "color_identity_equals",
    "rarity_equals_any",
    "rarity_excludes_any",
    "set_equals_any",
    "set_excludes_any",
    "artist_equals_any",
    "artist_excludes_any",
    "card_roles_contains_any",
    "card_roles_contains_all",
    "card_roles_excludes",
    "oracle_tags_contains_any",
    "oracle_tags_contains_all",
    "oracle_tags_excludes",
];

/// The request body that carries `filter` on `route`: the deal nests it, the searches are it.
fn body(route: &str, filter: Value) -> Value {
    if route == COMMANDER_DEAL_ROUTE {
        json!({ "filter": filter })
    } else {
        filter
    }
}

/// The sorted card names in `reply`, whichever route's shape it has.
fn names(reply: &Value) -> Vec<String> {
    let rows = reply
        .as_array()
        .or_else(|| reply["cards"].as_array())
        .or_else(|| reply["suggestions"].as_array())
        .unwrap();
    let mut names: Vec<String> = rows
        .iter()
        .map(|row| {
            let card = row.get("card").unwrap_or(row);
            card["scryfall_data"]["name"].as_str().unwrap().to_owned()
        })
        .collect();
    names.sort();
    names
}

#[sqlx::test]
async fn an_empty_list_never_fails_a_search(pool: sqlx::PgPool) {
    // Every search is a request, more than one burst's worth: the buckets refill at once.
    let limits = RateLimits::default().with_every_period(Duration::from_millis(1));
    let app = TestApp::with_limits(pool.clone(), &limits);
    let (token, _) = app.register_verified("emptylists").await;
    seed_cards(
        &pool,
        &[
            card("Krenko, Mob Boss")
                .mono("R")
                .type_line("Legendary Creature — Goblin Warrior")
                .oracle_text("Create a number of Goblin tokens.")
                .keywords(&["Haste"])
                .commander_legal(),
            card("Ezuri, Renegade Leader")
                .mono("G")
                .type_line("Legendary Creature — Elf Warrior")
                .commander_legal(),
            card("Sol Ring").color_identity("").type_line("Artifact"),
        ],
    )
    .await;
    let deck = app.create_deck(&token, "Empty lists", "commander").await;
    let deck_route = search_deck_cards_route(deck);

    let routes = [
        SEARCH_CARDS_ROUTE,
        SEARCH_COMMANDERS_ROUTE,
        &deck_route,
        COMMANDER_DEAL_ROUTE,
    ];

    let mut wrong: Vec<String> = Vec::new();
    for route in routes {
        let (status, unfiltered) = app.post(route, body(route, json!({})), Some(&token)).await;
        assert_eq!(status, StatusCode::OK, "{route} unfiltered: {unfiltered}");
        let everything = names(&unfiltered);
        assert!(everything.len() >= 2, "{route} unfiltered: {everything:?}");

        for field in TERM_PER_ITEM.into_iter().chain(OTHER_LISTS) {
            let (status, reply) = app
                .post(route, body(route, json!({ field: [] })), Some(&token))
                .await;
            if status != StatusCode::OK {
                wrong.push(format!("{route} {field}: {status}"));
                continue;
            }
            let found = names(&reply);
            if TERM_PER_ITEM.contains(&field) && found != everything {
                wrong.push(format!("{route} {field}: {found:?}, not {everything:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
