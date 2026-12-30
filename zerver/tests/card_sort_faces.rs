//! A Power or Toughness sort places a card by its front face's number when it has none of its
//! own, and [`CardSortKey::compare`] puts the same cards in the same order.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

mod common;

use common::{card, seed_cards};
use serde_json::json;
use zwipe::domain::card::ports::CardRepository;
use zwipe::outbound::sqlx::postgres::Postgres;
use zwipe_core::domain::card::search_card::card_filter::{CardQuery, CardSortKey, SortDirection};

#[sqlx::test]
async fn a_stat_sort_reads_the_front_face_when_the_card_has_no_numbers(pool: sqlx::PgPool) {
    let transformer = card("Transformer");
    let saga = card("Saga");
    let own_star = card("Own Star").power("*").toughness("*");
    let faces = [
        (
            transformer.id(),
            json!([
                { "name": "Front", "object": "card_face", "mana_cost": "", "power": "3", "toughness": "2" },
                { "name": "Back", "object": "card_face", "mana_cost": "", "power": "9", "toughness": "9" },
            ]),
        ),
        // Only its back has numbers, so it has no place in the order.
        (
            saga.id(),
            json!([
                { "name": "Front", "object": "card_face", "mana_cost": "" },
                { "name": "Back", "object": "card_face", "mana_cost": "", "power": "4", "toughness": "4" },
            ]),
        ),
        // Its own power isn't a number, and its faces don't stand in for it.
        (
            own_star.id(),
            json!([
                { "name": "Front", "object": "card_face", "mana_cost": "", "power": "5", "toughness": "5" },
            ]),
        ),
    ];
    seed_cards(
        &pool,
        &[
            card("Small").power("1").toughness("1"),
            transformer,
            card("Large").power("10").toughness("10"),
            saga,
            own_star,
            card("Spell"),
        ],
    )
    .await;
    for (id, faces) in faces {
        sqlx::query("UPDATE scryfall_data SET card_faces = $1 WHERE id = $2")
            .bind(faces)
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();
    }
    sqlx::query("REFRESH MATERIALIZED VIEW latest_cards")
        .execute(&pool)
        .await
        .unwrap();
    let repo = Postgres::from_pool(pool);

    for key in [CardSortKey::Power, CardSortKey::Toughness] {
        for (direction, expected) in [
            (SortDirection::Ascending, ["Small", "Transformer", "Large"]),
            (SortDirection::Descending, ["Large", "Transformer", "Small"]),
        ] {
            let query: CardQuery = serde_json::from_value(
                json!({ "limit": 250, "order_by": key, "direction": direction }),
            )
            .unwrap();
            let served = repo.search_cards(&query).await.unwrap();
            let names: Vec<&str> = served
                .iter()
                .map(|card| card.scryfall_data.name.as_str())
                .collect();
            assert_eq!(names, expected, "the server, {key:?} {direction:?}");
            assert!(
                served.is_sorted_by(|a, b| {
                    key.compare_in(&a.scryfall_data, &b.scryfall_data, direction)
                        .is_lt()
                }),
                "in memory, {key:?} {direction:?}"
            );
        }
    }
}
