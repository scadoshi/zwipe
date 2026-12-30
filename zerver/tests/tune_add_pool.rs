//! The cards Adds builds its candidate list from, as the SQL adapter reads them: which
//! printings are in the pool, where each stands by rank, and what a row carries.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    reason = "a test: helpers outside #[test] fns unwrap, and a panic is the failure report"
)]

mod common;

use common::{card, seed_cards};
use sqlx::PgPool;
use uuid::Uuid;
use zwipe::domain::tune::ports::TuneRepository;
use zwipe::outbound::sqlx::postgres::Postgres;

/// Marks every seeded printing as a paper card but the ones named in `digital`.
async fn print_on_paper(pool: &PgPool, digital: &[&str]) {
    let digital: Vec<String> = digital.iter().map(ToString::to_string).collect();
    sqlx::query("UPDATE scryfall_data SET games = '{paper}' WHERE NOT (name = ANY ($1))")
        .bind(&digital)
        .execute(pool)
        .await
        .unwrap();
}

#[sqlx::test]
async fn the_pool_holds_one_ranked_paper_printing_of_each_legal_card_inside_the_colors(
    pool: PgPool,
) {
    let english = Uuid::from_u128(0x27_0001);
    let japanese = Uuid::from_u128(0x27_0002);
    let shared = Some(Uuid::from_u128(0x27_0003));
    let universe = vec![
        card("Sol Ring")
            .type_line("Artifact")
            .mana_cost("{1}")
            .oracle_text("{T}: Add {C}{C}.")
            .categories(&["ramp"])
            .edhrec_rank(1)
            .commander_legal(),
        // Outside red, and still counted in every later card's place.
        card("Counterspell")
            .mono("U")
            .type_line("Instant")
            .edhrec_rank(2)
            .commander_legal(),
        card("Lightning Bolt")
            .mono("R")
            .type_line("Instant")
            .edhrec_rank(3)
            .commander_legal()
            .with_ids(english, shared),
        card("Lightning Bolt")
            .mono("R")
            .type_line("Instant")
            .edhrec_rank(3)
            .commander_legal()
            .lang("ja")
            .with_ids(japanese, shared),
        // A wipe tag its words don't bear out stays with the app's tags only.
        card("Flame Slash")
            .mono("R")
            .type_line("Sorcery")
            .oracle_text("Flame Slash deals 4 damage to target creature.")
            .categories(&["removal", "wipe"])
            .edhrec_rank(4)
            .commander_legal(),
        card("Shivan Dragon")
            .mono("R")
            .type_line("Creature — Dragon")
            .power("5")
            .toughness("5")
            .edhrec_rank(5)
            .commander_legal(),
        card("Chandra, Torch of Defiance")
            .mono("R")
            .type_line("Legendary Planeswalker — Chandra")
            .edhrec_rank(6)
            .commander_legal(),
        // Left out: a basic land, a card with no rank, one not legal, a token set, a card
        // that is only digital.
        card("Mountain")
            .color_identity("R")
            .type_line("Basic Land — Mountain")
            .edhrec_rank(7)
            .commander_legal(),
        card("Unranked")
            .mono("R")
            .type_line("Instant")
            .commander_legal(),
        card("Banned").mono("R").type_line("Instant").edhrec_rank(8),
        card("Goblin Token")
            .mono("R")
            .type_line("Creature — Goblin")
            .set_type("token")
            .edhrec_rank(9)
            .commander_legal(),
        card("Digital Only")
            .mono("R")
            .type_line("Instant")
            .edhrec_rank(10)
            .commander_legal(),
    ];
    seed_cards(&pool, &universe).await;
    print_on_paper(&pool, &["Digital Only"]).await;
    sqlx::query("UPDATE scryfall_data SET loyalty = '4' WHERE name LIKE 'Chandra%'")
        .execute(&pool)
        .await
        .unwrap();

    let repo = Postgres::from_pool(pool.clone());
    let found = repo.fetch_add_pool(&["R".to_owned()], &[]).await.unwrap();

    let listed: Vec<(&str, usize, i32)> = found
        .iter()
        .map(|row| (row.card.name.as_str(), row.place, row.rank))
        .collect();
    assert_eq!(
        listed,
        [
            ("Sol Ring", 1, 1),
            ("Lightning Bolt", 3, 3),
            ("Flame Slash", 4, 4),
            ("Shivan Dragon", 5, 5),
            ("Chandra, Torch of Defiance", 6, 6),
        ]
    );
    let named = |name: &str| found.iter().find(|row| row.card.name == name).unwrap();
    let ring = named("Sol Ring");
    assert_eq!(ring.card.roles, ["ramp"]);
    assert_eq!(ring.card.cost, "{1}");
    assert_eq!(ring.card.text, "{T}: Add {C}{C}.");
    assert_eq!(ring.card.quantity, 1);
    assert_eq!(ring.card.size, None);
    assert_eq!(named("Lightning Bolt").card.scryfall_data_id, english);
    let slash = named("Flame Slash");
    assert_eq!(slash.card.roles, ["removal"]);
    assert_eq!(slash.app_roles, ["removal", "wipe"]);
    assert_eq!(named("Shivan Dragon").card.size.as_deref(), Some("5/5"));
    assert_eq!(
        named("Chandra, Torch of Defiance").card.size.as_deref(),
        Some("loyalty 4")
    );

    let colorless = repo.fetch_add_pool(&[], &[]).await.unwrap();
    let names: Vec<&str> = colorless.iter().map(|row| row.card.name.as_str()).collect();
    assert_eq!(names, ["Sol Ring"]);
}
