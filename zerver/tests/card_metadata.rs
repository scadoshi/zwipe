//! Card metadata list endpoints (the filter-dropdown sources) + printings.
//! These are DISTINCT/tokenizing queries over `latest_cards`; a broken one
//! silently empties a filter dropdown, so a smoke test over a known fixture set
//! is worth having. All are public (no auth).
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    reason = "a test: helpers outside #[test] fns unwrap, and a panic is the failure report"
)]

use zwipe_core::http::paths::{
    GET_ARTISTS_ROUTE, GET_CARD_TYPES_ROUTE, GET_KEYWORDS_ROUTE, GET_LANGUAGES_ROUTE,
    GET_ORACLE_WORDS_ROUTE, GET_SETS_ROUTE, printings_route,
};
mod common;

use axum::http::StatusCode;
use common::{TestApp, card, seed_cards};
use uuid::Uuid;

/// The string list a metadata endpoint returns.
async fn list(app: &TestApp, path: &str) -> Vec<String> {
    let (status, body) = app.get(path, None).await;
    assert_eq!(status, StatusCode::OK, "GET {path}: {body}");
    body.as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

#[sqlx::test]
async fn metadata_endpoints_return_distinct_values(pool: sqlx::PgPool) {
    seed_cards(
        &pool,
        &[
            card("Goblin Guide")
                .type_line("Creature — Goblin")
                .keywords(&["Haste"])
                .artist("Alice Art")
                .set("M10", "Magic 2010"),
            card("Serra Angel")
                .type_line("Creature — Angel")
                .keywords(&["Flying", "Vigilance"])
                .artist("Bob Art")
                .set("M10", "Magic 2010"),
            card("Ancestral Recall")
                .type_line("Instant")
                .lang("ja")
                .artist("Alice Art"),
        ],
    )
    .await;

    let artists = list(&app_of(pool.clone()), GET_ARTISTS_ROUTE).await;
    assert_eq!(
        artists,
        vec!["Alice Art", "Bob Art"],
        "distinct + sorted, no duplicate Alice"
    );

    let sets = list(&app_of(pool.clone()), GET_SETS_ROUTE).await;
    assert!(
        sets.contains(&"Magic 2010".to_string()) && sets.contains(&"Test Set".to_string()),
        "{sets:?}"
    );

    let langs = list(&app_of(pool.clone()), GET_LANGUAGES_ROUTE).await;
    assert!(
        langs.contains(&"en".to_string()) && langs.contains(&"ja".to_string()),
        "{langs:?}"
    );

    // keywords are de-duped across cards and served in printed casing
    let keywords = list(&app_of(pool.clone()), GET_KEYWORDS_ROUTE).await;
    assert_eq!(
        keywords,
        vec!["Flying", "Haste", "Vigilance"],
        "{keywords:?}"
    );

    // types are tokenized from type_line (stored case); stop words excluded
    let types = list(&app_of(pool.clone()), GET_CARD_TYPES_ROUTE).await;
    assert!(types.contains(&"Creature".to_string()), "{types:?}");
    assert!(types.contains(&"Instant".to_string()), "{types:?}");
    assert!(
        !types.iter().any(|t| t == "of" || t == "the"),
        "stop words excluded: {types:?}"
    );
}

#[sqlx::test]
async fn printings_returns_all_printings_of_an_oracle(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let shared = Uuid::from_u128(0x0b00);
    seed_cards(
        &pool,
        &[
            card("Reprinted Card")
                .oracle(Some(shared))
                .set("A", "Alpha Set"),
            card("Reprinted Card")
                .oracle(Some(shared))
                .set("B", "Beta Set"),
            card("Unrelated Card"), // its own oracle, must not appear
        ],
    )
    .await;

    let (status, body) = app.get(&printings_route(shared), None).await;
    assert_eq!(status, StatusCode::OK, "printings: {body}");
    let printings = body.as_array().unwrap();
    assert_eq!(printings.len(), 2, "both printings of the shared oracle");
    assert!(
        printings
            .iter()
            .all(|c| c["scryfall_data"]["name"] == "Reprinted Card"),
        "only the reprinted card: {body}"
    );
}

/// A fresh `TestApp` over a cloned pool. The metadata test issues several
/// independent public GETs and each helper call wants an app to drive.
fn app_of(pool: sqlx::PgPool) -> TestApp {
    TestApp::new(pool)
}

#[sqlx::test]
async fn keyword_list_drops_flavor_words_and_mana_letters(pool: sqlx::PgPool) {
    seed_cards(
        &pool,
        &[
            card("Sky Tester")
                .keywords(&[
                    "Flying",
                    "Double strike",
                    "Landfall",
                    "Abandon ship",
                    "Chainsword",
                ])
                .oracle_text("{B/G}{T}: Add {C}. Draw a card."),
            card("Mana Tester").keywords(&["First strike", " flying "]),
        ],
    )
    .await;

    let keywords = list(&app_of(pool.clone()), GET_KEYWORDS_ROUTE).await;
    assert_eq!(
        keywords,
        vec!["Double strike", "First strike", "Flying", "Landfall"],
        "real keywords only, printed casing, sorted: {keywords:?}"
    );

    let words = list(&app_of(pool.clone()), GET_ORACLE_WORDS_ROUTE).await;
    for junk in ["b", "bg", "t", "c", "g"] {
        assert!(
            !words.iter().any(|w| w == junk),
            "{junk} is mana, not a word: {words:?}"
        );
    }
    assert!(words.contains(&"draw".to_string()), "{words:?}");
}

/// Shipped clients send the lowercase names they were served; the list now serves printed
/// casing, so a filter must match whichever casing arrives.
#[sqlx::test]
async fn keyword_filters_match_any_casing(pool: sqlx::PgPool) {
    use serde_json::json;
    use zwipe::domain::card::ports::CardRepository;
    use zwipe::outbound::sqlx::postgres::Postgres;
    use zwipe_core::domain::card::search_card::card_filter::CardQuery;

    seed_cards(
        &pool,
        &[
            card("Goblin Guide").keywords(&["Haste"]),
            card("Serra Angel").keywords(&["Flying", "Vigilance"]),
        ],
    )
    .await;
    let repo = Postgres::from_pool(pool.clone());

    for casing in ["haste", "Haste", "HASTE"] {
        let query: CardQuery =
            serde_json::from_value(json!({ "keywords_contains_any": [casing] })).unwrap();
        let found = repo.search_cards(&query).await.unwrap();
        let names: Vec<_> = found
            .iter()
            .map(|c| c.scryfall_data.name.as_str())
            .collect();
        assert_eq!(names, vec!["Goblin Guide"], "contains_any {casing}");

        let query: CardQuery =
            serde_json::from_value(json!({ "keywords_excludes": [casing] })).unwrap();
        let found = repo.search_cards(&query).await.unwrap();
        assert!(
            found.iter().all(|c| c.scryfall_data.name != "Goblin Guide"),
            "excludes {casing}"
        );
    }
}
