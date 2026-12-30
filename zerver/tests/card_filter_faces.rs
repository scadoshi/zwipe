//! Oracle text, Power and Toughness read a card's faces when the card's own are empty, and the
//! database search and the in-memory `CardCriteria::matches` keep the same cards.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    reason = "a test: helpers outside #[test] fns unwrap, and a panic is the failure report"
)]

mod common;

use common::{CardFixture, card, seed_cards};
use serde_json::{Value, json};
use zwipe::domain::card::ports::CardRepository;
use zwipe::outbound::sqlx::postgres::Postgres;
use zwipe_core::domain::card::search_card::card_filter::CardQuery;

/// Seeds each card with its faces, given as (text, power, toughness), front first.
type Face<'a> = (&'a str, Option<&'a str>, Option<&'a str>);

async fn seed_with_faces(pool: &sqlx::PgPool, cards: &[(CardFixture, &[Face<'_>])]) {
    let fixtures: Vec<CardFixture> = cards.iter().map(|(card, _)| card.clone()).collect();
    seed_cards(pool, &fixtures).await;
    for (card, faces) in cards.iter().filter(|(_, faces)| !faces.is_empty()) {
        let faces: Vec<Value> = faces
            .iter()
            .map(|(text, power, toughness)| {
                json!({
                    "name": card.name(), "object": "card_face", "mana_cost": "",
                    "oracle_text": text, "power": power, "toughness": toughness,
                })
            })
            .collect();
        sqlx::query("UPDATE scryfall_data SET card_faces = $1 WHERE id = $2")
            .bind(json!(faces))
            .bind(card.id())
            .execute(pool)
            .await
            .unwrap();
    }
    sqlx::query("REFRESH MATERIALIZED VIEW latest_cards")
        .execute(pool)
        .await
        .unwrap();
}

#[sqlx::test]
async fn oracle_text_and_numbers_read_the_faces_when_the_card_has_none(pool: sqlx::PgPool) {
    seed_with_faces(
        &pool,
        &[
            (
                card("Adventurer").power("1").toughness("4"),
                &[
                    ("Flying", Some("1"), Some("4")),
                    ("Draw a card.", None, None),
                ],
            ),
            (
                card("Transformer"),
                &[
                    ("Draw a card, then discard.", Some("3"), Some("2")),
                    ("Trample", Some("5"), Some("6")),
                ],
            ),
            // Only its back has numbers, so no search by number finds it.
            (
                card("Saga"),
                &[
                    ("Destroy target land.", None, None),
                    ("", Some("3"), Some("2")),
                ],
            ),
            // Its own text and numbers win over its faces'.
            (
                card("Own Words")
                    .oracle_text("Trample")
                    .power("7")
                    .toughness("7"),
                &[("Draw a card.", Some("3"), Some("2"))],
            ),
            (card("Plain Draw").oracle_text("Draw a card."), &[]),
            (card("Vanilla").power("3").toughness("2"), &[]),
            // The end of one face and the start of the next are not one phrase.
            (
                card("Split Phrase"),
                &[("Then draw", None, None), ("a card", None, None)],
            ),
        ],
    )
    .await;
    let repo = Postgres::from_pool(pool);
    let every: CardQuery = serde_json::from_value(json!({ "limit": 250 })).unwrap();
    let all = repo.search_cards(&every).await.unwrap();
    assert_eq!(all.len(), 7);

    let cases: [(Value, &[&str]); 10] = [
        (
            json!({ "oracle_text_contains": "draw a card" }),
            &["Adventurer", "Plain Draw", "Transformer"],
        ),
        (
            json!({ "oracle_text_contains_any": ["destroy", "trample"] }),
            &["Own Words", "Saga", "Transformer"],
        ),
        (
            json!({ "oracle_text_contains_all": ["draw a card", "trample"] }),
            &["Transformer"],
        ),
        (
            json!({ "oracle_text_not_contains": "draw a card" }),
            &["Own Words", "Saga", "Split Phrase", "Vanilla"],
        ),
        (
            json!({ "oracle_text_excludes_any": ["draw a card", "destroy"] }),
            &["Own Words", "Split Phrase", "Vanilla"],
        ),
        (json!({ "power_equals": 3 }), &["Transformer", "Vanilla"]),
        (
            json!({ "power_range": [1, 3] }),
            &["Adventurer", "Transformer", "Vanilla"],
        ),
        (json!({ "power_equals": 5 }), &[]),
        (
            json!({ "toughness_equals": 2 }),
            &["Transformer", "Vanilla"],
        ),
        (
            json!({ "toughness_range": [2, 4] }),
            &["Adventurer", "Transformer", "Vanilla"],
        ),
    ];
    for (mut criteria, expected) in cases {
        let label = criteria.to_string();
        if let Some(fields) = criteria.as_object_mut() {
            fields.insert("limit".to_owned(), json!(250));
        }
        let query: CardQuery = serde_json::from_value(criteria).unwrap();
        let served = repo.search_cards(&query).await.unwrap();
        let mut server: Vec<&str> = served
            .iter()
            .map(|card| card.scryfall_data.name.as_str())
            .collect();
        server.sort_unstable();
        let mut client: Vec<&str> = all
            .iter()
            .filter(|card| query.criteria().matches(card))
            .map(|card| card.scryfall_data.name.as_str())
            .collect();
        client.sort_unstable();
        assert_eq!(server, expected, "the server, {label}");
        assert_eq!(client, expected, "the deck page, {label}");
    }
}
