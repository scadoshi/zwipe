//! An import line finds its card when a notes app or a document changed how the name is
//! spelled: curly quotes for straight ones, a no-break space for a space, or two spaces in
//! a row. A name that finds nothing comes back as it was typed.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    reason = "a test: helpers unwrap, and a panic is the failure report"
)]

mod common;

use axum::http::StatusCode;
use common::{CardFixture, TestApp, card, seed_cards};
use serde_json::{Value, json};
use uuid::Uuid;
use zwipe_core::http::paths::import_deck_cards_route;

/// A signed-in user's deck, emptied before each import.
struct Deck {
    app: TestApp,
    pool: sqlx::PgPool,
    token: String,
    id: Uuid,
}

impl Deck {
    async fn new(pool: sqlx::PgPool) -> Self {
        let app = TestApp::new(pool.clone());
        let (token, _) = app.register_verified("speller").await;
        let id = app.create_deck(&token, "Spelling", "commander").await;
        Self {
            app,
            pool,
            token,
            id,
        }
    }

    /// Imports `text` alone: the printings that land and the server's answer.
    async fn import(&self, text: &str) -> (Vec<Uuid>, Value) {
        sqlx::query("DELETE FROM deck_cards WHERE deck_id = $1")
            .bind(self.id)
            .execute(&self.pool)
            .await
            .unwrap();
        let (status, body) = self
            .app
            .post(
                &import_deck_cards_route(self.id),
                json!({ "text": text }),
                Some(&self.token),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "import {text:?}: {body}");
        let landed =
            sqlx::query_scalar("SELECT scryfall_data_id FROM deck_cards WHERE deck_id = $1")
                .bind(self.id)
                .fetch_all(&self.pool)
                .await
                .unwrap();
        (landed, body)
    }
}

/// Asserts that each spelling lands `card`, bare and with its set and number (`tst`, 7).
async fn assert_lands(pool: sqlx::PgPool, card: CardFixture, spellings: &[&str]) {
    let card = card.set("tst", "Test Set").collector_number("7");
    seed_cards(&pool, std::slice::from_ref(&card)).await;
    let deck = Deck::new(pool).await;
    let mut missed = Vec::new();
    for spelling in spellings {
        for line in [
            format!("1 {spelling}"),
            format!("1 {spelling} (TST) 7"),
            format!("1 {spelling} *F*"),
            format!("1\u{a0}{spelling}\u{a0}(TST)\u{a0}7\u{a0}*F*"),
            format!("1 {spelling}\u{a0}*F*"),
        ] {
            let (landed, body) = deck.import(&line).await;
            if landed != [card.id()] {
                missed.push(format!("{line:?}: {body}"));
            }
        }
    }
    assert!(missed.is_empty(), "not landed: {missed:#?}");
}

#[sqlx::test]
async fn a_curly_apostrophe_finds_the_card(pool: sqlx::PgPool) {
    let spellings = ["Urza's Saga", "Urza\u{2019}s Saga", "Urza\u{2018}s Saga"];
    assert_lands(pool, card("Urza's Saga"), &spellings).await;
}

#[sqlx::test]
async fn curly_double_quotes_find_the_card(pool: sqlx::PgPool) {
    let name = "\"Ach! Hans, Run!\"";
    let spellings = [name, "\u{201c}Ach! Hans, Run!\u{201d}"];
    assert_lands(pool, card(name), &spellings).await;
}

#[sqlx::test]
async fn a_no_break_space_or_two_spaces_find_the_card(pool: sqlx::PgPool) {
    let spellings = ["Sol Ring", "Sol\u{a0}Ring", "Sol  Ring", "Sol \u{a0} Ring"];
    assert_lands(pool, card("Sol Ring"), &spellings).await;
}

#[sqlx::test]
async fn a_double_faced_name_finds_the_card(pool: sqlx::PgPool) {
    let name = "Urza's Trawler // Urza's Bog";
    let spellings = [
        name,
        "Urza\u{2019}s  Trawler\u{a0}//\u{a0}Urza\u{2019}s Bog",
        "Urza\u{2019}s\u{a0}Trawler / Urza\u{2019}s Bog",
        "Urza\u{2019}s  Trawler",
    ];
    assert_lands(pool, card(name), &spellings).await;
}

#[sqlx::test]
async fn a_name_the_catalog_spells_with_those_characters_still_lands(pool: sqlx::PgPool) {
    let name = "Urza\u{2019}s  \u{201c}Odd\u{201d}\u{a0}Card";
    assert_lands(pool, card(name), &[name]).await;
}

#[sqlx::test]
async fn a_name_that_finds_nothing_comes_back_as_typed(pool: sqlx::PgPool) {
    let deck = Deck::new(pool).await;
    let typed = "Nobody\u{2019}s  \u{201c}Real\u{201d}\u{a0}Card";
    let (landed, body) = deck.import(&format!("1 {typed}")).await;
    assert!(landed.is_empty(), "{body}");
    let names: Vec<&str> = body
        .pointer("/unresolved")
        .or_else(|| body.pointer("/data/unresolved"))
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .filter_map(|card| card.get("name")?.as_str())
        .collect();
    assert_eq!(names, [typed]);
}

#[sqlx::test]
async fn a_list_copied_from_arena_fails_no_line(pool: sqlx::PgPool) {
    let commander = card("Atraxa, Praetors' Voice").set("2x2", "Double Masters 2022");
    let cards = [
        commander.collector_number("190"),
        card("Lurrus of the Dream-Den"),
        card("Sol Ring"),
        card("Rest in Peace"),
        card("Opt"),
    ];
    seed_cards(&pool, &cards).await;
    let deck = Deck::new(pool).await;
    let (landed, body) = deck
        .import(
            "About\nName Counters\n\nCommander\n1 Atraxa, Praetors' Voice (2X2) 190\n\n\
             Companion\n1 Lurrus of the Dream-Den\n\nDeck\n1 Sol Ring\n\n\
             Sideboard\n1 Rest in Peace\n\nMaybeboard\n1 Opt\n",
        )
        .await;
    assert_eq!(landed.len(), cards.len(), "{body}");
    let failed = body
        .pointer("/unresolved")
        .or_else(|| body.pointer("/data/unresolved"))
        .and_then(Value::as_array)
        .unwrap();
    assert!(failed.is_empty(), "{body}");
    let boards: Vec<(String, String)> = sqlx::query_as(
        "SELECT s.name, d.board::text FROM deck_cards d
         JOIN scryfall_data s ON s.id = d.scryfall_data_id
         WHERE d.deck_id = $1 ORDER BY s.name",
    )
    .bind(deck.id)
    .fetch_all(&deck.pool)
    .await
    .unwrap();
    let boards: Vec<(&str, &str)> = boards
        .iter()
        .map(|(name, board)| (name.as_str(), board.as_str()))
        .collect();
    assert_eq!(
        boards,
        [
            ("Atraxa, Praetors' Voice", "deck"),
            ("Lurrus of the Dream-Den", "deck"),
            ("Opt", "maybeboard"),
            ("Rest in Peace", "sideboard"),
            ("Sol Ring", "deck"),
        ]
    );
}

#[sqlx::test]
async fn replace_leaves_a_board_whose_heading_has_no_cards(pool: sqlx::PgPool) {
    let cards = [card("Sol Ring"), card("Rest in Peace"), card("Opt")];
    seed_cards(&pool, &cards).await;
    let deck = Deck::new(pool).await;
    deck.import("Deck\n1 Sol Ring\n\nMaybeboard\n1 Rest in Peace")
        .await;
    let (status, body) = deck
        .app
        .post(
            &import_deck_cards_route(deck.id),
            json!({ "text": "Deck\n1 Opt\n\nMaybeboard\n", "mode": "replace" }),
            Some(&deck.token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let kept: Vec<(String, String)> = sqlx::query_as(
        "SELECT s.name, d.board::text FROM deck_cards d
         JOIN scryfall_data s ON s.id = d.scryfall_data_id
         WHERE d.deck_id = $1 ORDER BY s.name",
    )
    .bind(deck.id)
    .fetch_all(&deck.pool)
    .await
    .unwrap();
    let kept: Vec<(&str, &str)> = kept
        .iter()
        .map(|(name, board)| (name.as_str(), board.as_str()))
        .collect();
    assert_eq!(kept, [("Opt", "deck"), ("Rest in Peace", "maybeboard")]);
}

#[sqlx::test]
async fn a_name_typed_without_its_accents_finds_the_card(pool: sqlx::PgPool) {
    let spellings = [
        "Lim-D\u{fb}l's Vault",
        "Lim-Dul's Vault",
        "lim-dul\u{2019}s  vault",
        "Lim-Du\u{302}l's Vault",
    ];
    assert_lands(pool, card("Lim-D\u{fb}l's Vault"), &spellings).await;
}

#[sqlx::test]
async fn a_double_faced_name_without_its_accents_finds_the_card(pool: sqlx::PgPool) {
    let spellings = [
        "Seance Hall // Dandan Pool",
        "Seance Hall / Dandan Pool",
        "Seance Hall",
        "Se\u{301}ance Hall",
    ];
    assert_lands(
        pool,
        card("S\u{e9}ance Hall // Dand\u{e2}n Pool"),
        &spellings,
    )
    .await;
}

#[sqlx::test]
async fn the_spelling_as_written_wins(pool: sqlx::PgPool) {
    let (plain, accented) = (card("Seance"), card("S\u{e9}ance"));
    seed_cards(&pool, &[plain.clone(), accented.clone()]).await;
    let deck = Deck::new(pool).await;
    for (typed, want) in [("Seance", &plain), ("S\u{e9}ance", &accented)] {
        // The unknown line sends the import to its second lookup.
        let (landed, body) = deck.import(&format!("1 {typed}\n1 Nobody")).await;
        assert_eq!(landed, [want.id()], "{typed}: {body}");
    }
}

#[sqlx::test]
async fn a_name_two_accented_cards_share_lands_the_first_by_name(pool: sqlx::PgPool) {
    seed_cards(&pool, &[card("S\u{ea}ance"), card("S\u{e9}ance")]).await;
    let first: Uuid = sqlx::query_scalar("SELECT id FROM latest_cards ORDER BY name LIMIT 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    let (landed, body) = Deck::new(pool).await.import("1 Seance").await;
    assert_eq!(landed, [first], "{body}");
}
