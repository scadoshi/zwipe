//! The cards Adds builds its candidate list from, as the SQL adapter reads them: which
//! printings are in the pool, where each stands by rank, and what a row carries.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    clippy::print_stdout,
    reason = "a test: helpers outside #[test] fns unwrap and add up sizes, a panic is the \
              failure report, and the timed test prints what it measured"
)]

mod common;

use std::collections::HashMap;
use std::time::Instant;

use common::{card, seed_cards};
use serde::Deserialize;
use sqlx::types::Json;
use sqlx::{PgPool, Row};
use uuid::Uuid;
use zwipe::domain::tune::adds::candidates::{self, FILLER_DEPTH, PoolCard, Printing, RANKED_DEPTH};
use zwipe::domain::tune::adds::prompt::LIST_SIZE;
use zwipe::domain::tune::brief::{
    self, Brief, BriefCard, BriefCommander, BriefMetrics, BriefTarget, TargetSource, target_name,
};
use zwipe::domain::tune::ports::TuneRepository;
use zwipe::outbound::sqlx::postgres::Postgres;
use zwipe::outbound::sqlx::tune::pool::{self, Placed};
use zwipe_core::domain::card::models::synergy::SynergyPayload;
use zwipe_core::domain::card::scryfall_data::card_faces::CardFaces;
use zwipe_core::domain::deck::TargetKind;

/// The pool as one query reads it, placing, narrowing to the colors and cutting at the depths
/// in SQL: what the pool held in memory must equal row for row.
const SINGLE_QUERY: &str = r"
    WITH legal AS (
        SELECT DISTINCT ON (s.oracle_id)
               s.id, s.name, s.oracle_id, s.mana_cost, s.cmc, s.type_line, s.oracle_text,
               s.card_faces, s.color_identity, s.edhrec_rank, s.power, s.toughness,
               s.loyalty
        FROM scryfall_data s
        WHERE s.legalities->>'commander' = 'legal'
          AND s.edhrec_rank IS NOT NULL
          AND s.layout NOT IN ('token', 'double_faced_token', 'art_series', 'emblem',
                               'planar', 'scheme', 'vanguard', 'reversible_card')
          AND s.set_type NOT IN ('token', 'memorabilia', 'funny', 'minigame', 'alchemy')
          AND 'paper' = ANY (s.games)
          AND coalesce(s.type_line, '') NOT LIKE 'Basic %'
          AND coalesce(s.type_line, '') !~ '(Token|Conspiracy|Sticker|Attraction|Dungeon)'
        ORDER BY s.oracle_id, (s.lang = 'en') DESC, s.released_at DESC, s.id
    ),
    placed AS (
        SELECT legal.*, row_number() OVER (ORDER BY edhrec_rank, oracle_id) AS place
        FROM legal
    ),
    inside AS (
        SELECT placed.*, row_number() OVER (ORDER BY place) AS inside_place
        FROM placed
        WHERE color_identity <@ $1::text[]
    )
    SELECT id, name, mana_cost, cmc, type_line, oracle_text, card_faces, power, toughness,
           loyalty, edhrec_rank, place,
           (SELECT p.card_roles
            FROM card_profiles p
            JOIN scryfall_data s2 ON s2.id = p.scryfall_data_id
            WHERE s2.oracle_id = inside.oracle_id
              AND jsonb_typeof(p.card_roles) = 'array'
            ORDER BY s2.id
            LIMIT 1) AS roles
    FROM inside
    WHERE place <= $3
       OR inside_place <= $4
       OR lower(name) = ANY ($2::text[])
       OR lower(split_part(name, ' // ', 1)) = ANY ($2::text[])
    ORDER BY place
";

/// The pool for `identity` and `names` as [`SINGLE_QUERY`] reads it from `pool`.
async fn single_query_pool(pool: &PgPool, identity: &[String], names: &[String]) -> Vec<PoolCard> {
    let rows = sqlx::query(SINGLE_QUERY)
        .bind(identity)
        .bind(names)
        .bind(i64::try_from(FILLER_DEPTH).unwrap())
        .bind(i64::try_from(RANKED_DEPTH).unwrap())
        .fetch_all(pool)
        .await
        .unwrap();
    let cards = rows.into_iter().map(|row| {
        let faces: Option<Json<CardFaces>> = row.get("card_faces");
        let roles: Option<Json<Vec<String>>> = row.get("roles");
        let mana_value: Option<f64> = row.get("cmc");
        let place: i64 = row.get("place");
        PoolCard::from(Printing {
            id: row.get("id"),
            name: row.get("name"),
            mana_cost: row.get("mana_cost"),
            mana_value: mana_value.unwrap_or(0.0),
            type_line: row.get("type_line"),
            oracle_text: row.get("oracle_text"),
            faces: faces.map_or_default(|faces| faces.0.to_vec()),
            power: row.get("power"),
            toughness: row.get("toughness"),
            loyalty: row.get("loyalty"),
            roles: roles.map_or_default(|roles| roles.0),
            rank: row.get("edhrec_rank"),
            place: usize::try_from(place).unwrap(),
        })
    });
    cards.collect()
}

/// A color identity from its letters.
fn colors(letters: &str) -> Vec<String> {
    letters.chars().map(String::from).collect()
}

/// The three commanders' colors every comparison runs: three colors, one, and all five.
const COLOR_SETS: [&str; 3] = ["RWB", "R", "WUBRG"];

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

#[sqlx::test]
async fn the_pool_from_memory_equals_the_single_query_for_three_color_sets(pool: PgPool) {
    let colored = [
        ("Sol Ring", ""),
        ("Counterspell", "U"),
        ("Lightning Bolt", "R"),
        ("Lightning Helix", "RW"),
        ("Swords to Plowshares", "W"),
        ("Mortify", "WB"),
        ("Kaya's Guile", "WB"),
        ("Mardu Charm", "RWB"),
        ("Fire // Ice", "UR"),
        ("Rakdos Charm", "BR"),
        ("Wear // Tear", "RW"),
        ("Cultivate", "G"),
        ("Atraxa, Praetors' Voice", "WUBG"),
        ("Jodah, the Unifier", "WUBRG"),
        ("Dark Ritual", "B"),
    ];
    let universe: Vec<_> = (1..)
        .zip(colored)
        .map(|(rank, (name, identity))| {
            card(name)
                .color_identity(identity)
                .type_line("Instant")
                .oracle_text("Draw a card.")
                .categories(&["draw"])
                .edhrec_rank(rank)
                .commander_legal()
        })
        .collect();
    seed_cards(&pool, &universe).await;
    print_on_paper(&pool, &[]).await;
    let names = [
        "mardu charm".to_owned(),
        "wear".to_owned(),
        "fire // ice".to_owned(),
        "cultivate".to_owned(),
        "not a card".to_owned(),
    ];

    let repo = Postgres::from_pool(pool.clone());
    for letters in COLOR_SETS {
        let identity = colors(letters);
        let from_memory = repo.fetch_add_pool(&identity, &names).await.unwrap();
        let from_query = single_query_pool(&pool, &identity, &names).await;
        assert!(
            !from_query.is_empty(),
            "{letters}: the single query found nothing"
        );
        assert_eq!(from_memory, from_query, "{letters}");
    }
    let mardu = repo.fetch_add_pool(&colors("RWB"), &[]).await.unwrap();
    let listed: Vec<(&str, usize)> = mardu
        .iter()
        .map(|row| (row.card.name.as_str(), row.place))
        .collect();
    assert_eq!(
        listed,
        [
            ("Sol Ring", 1),
            ("Lightning Bolt", 3),
            ("Lightning Helix", 4),
            ("Swords to Plowshares", 5),
            ("Mortify", 6),
            ("Kaya's Guile", 7),
            ("Mardu Charm", 8),
            ("Rakdos Charm", 10),
            ("Wear // Tear", 11),
            ("Dark Ritual", 15),
        ]
    );
}

#[sqlx::test]
async fn the_pool_is_read_once_and_later_calls_do_not_see_the_database(pool: PgPool) {
    let universe = vec![
        card("Sol Ring")
            .type_line("Artifact")
            .edhrec_rank(1)
            .commander_legal(),
        card("Lightning Bolt")
            .mono("R")
            .type_line("Instant")
            .edhrec_rank(2)
            .commander_legal(),
    ];
    seed_cards(&pool, &universe).await;
    print_on_paper(&pool, &[]).await;
    let repo = Postgres::from_pool(pool.clone());
    let first = repo.fetch_add_pool(&colors("R"), &[]).await.unwrap();
    assert_eq!(first.len(), 2);

    sqlx::query("UPDATE scryfall_data SET edhrec_rank = NULL")
        .execute(&pool)
        .await
        .unwrap();
    let held = repo
        .clone()
        .fetch_add_pool(&colors("R"), &[])
        .await
        .unwrap();
    assert_eq!(held, first, "a clone of the adapter shares the held list");
    let colorless = repo.fetch_add_pool(&[], &[]).await.unwrap();
    assert_eq!(
        colorless.len(),
        1,
        "another commander is served from the list"
    );
    let fresh = Postgres::from_pool(pool.clone());
    let reread = fresh.fetch_add_pool(&colors("R"), &[]).await.unwrap();
    assert!(reread.is_empty(), "a new adapter reads the database");
}

#[sqlx::test]
async fn a_pool_asked_for_after_the_warm_up_makes_no_query(pool: PgPool) {
    let universe = vec![
        card("Sol Ring")
            .type_line("Artifact")
            .edhrec_rank(1)
            .commander_legal(),
        card("Lightning Bolt")
            .mono("R")
            .type_line("Instant")
            .edhrec_rank(2)
            .commander_legal(),
    ];
    seed_cards(&pool, &universe).await;
    print_on_paper(&pool, &[]).await;
    let repo = Postgres::from_pool(pool.clone());
    repo.warm_add_pool().await.unwrap();

    // A closed pool answers no query, so what comes back now was held.
    pool.close().await;
    let cold = Postgres::from_pool(pool.clone());
    assert!(
        cold.fetch_add_pool(&colors("R"), &[]).await.is_err(),
        "an adapter that was not warmed has to query, and can't"
    );
    assert!(
        cold.warm_add_pool().await.is_err(),
        "a warm-up that can't read says so and holds nothing"
    );
    let red = repo.fetch_add_pool(&colors("R"), &[]).await.unwrap();
    let names: Vec<&str> = red.iter().map(|card| card.card.name.as_str()).collect();
    assert_eq!(names, ["Sol Ring", "Lightning Bolt"]);
    let colorless = repo.clone().fetch_add_pool(&[], &[]).await.unwrap();
    assert_eq!(colorless.len(), 1, "a clone is served from the same list");
}

/// The bytes `placed` holds, roughly: each card's own size and the text of its strings,
/// without the allocator's overhead.
fn rough_bytes(placed: &[Placed]) -> usize {
    let texts = |all: &[String]| -> usize {
        all.iter()
            .map(|text| size_of::<String>() + text.len())
            .sum()
    };
    let held = placed.iter().map(|card| {
        let brief = &card.card.card;
        size_of::<Placed>()
            + card.name.len()
            + card.front.len()
            + texts(&card.identity)
            + texts(&card.card.app_roles)
            + texts(&brief.roles)
            + brief.name.len()
            + brief.cost.len()
            + brief.type_line.len()
            + brief.text.len()
            + brief.size.as_ref().map_or(0, String::len)
    });
    held.sum()
}

/// This process's resident memory in kilobytes, as Linux reports it.
fn resident_kb() -> usize {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = status.lines().find(|line| line.starts_with("VmRSS:"));
    let number = line.unwrap().split_whitespace().nth(1).unwrap();
    number.parse().unwrap()
}

/// Compares and times the pool on a whole card catalog. Reads the catalog's address from
/// `WORKSHOP_POOL_CATALOG_URL` and writes nothing to it.
#[tokio::test]
#[ignore = "needs a full card catalog: set WORKSHOP_POOL_CATALOG_URL"]
async fn on_a_full_catalog_the_pool_from_memory_equals_the_single_query_and_is_timed() {
    let url = std::env::var("WORKSHOP_POOL_CATALOG_URL").unwrap();
    let pool = PgPool::connect(&url).await.unwrap();
    let repo = Postgres::from_pool(pool.clone());

    let before_kb = resident_kb();
    let started = Instant::now();
    let cold = repo.fetch_add_pool(&colors("RWB"), &[]).await.unwrap();
    let cold_took = started.elapsed();
    let after_kb = resident_kb();
    println!("cold call, R W B: {cold_took:?}, {} rows", cold.len());
    println!("resident memory: {before_kb} kB before, {after_kb} kB after the first call");

    let placed = pool::fetch_placed(&pool).await.unwrap();
    println!(
        "placed list: {} cards, about {} bytes",
        placed.len(),
        rough_bytes(&placed)
    );
    // Names past both depths, so each color set takes some rows by name alone.
    let deep = placed.iter().filter(|card| card.card.place > 8000);
    let mut names: Vec<String> = deep
        .clone()
        .step_by(400)
        .map(|card| card.name.clone())
        .collect();
    let two_faced = deep.filter(|card| card.name != card.front).take(5);
    names.extend(two_faced.map(|card| card.front.clone()));
    drop(placed);

    for letters in COLOR_SETS {
        let identity = colors(letters);
        let mut warm = Vec::new();
        let mut from_memory = Vec::new();
        for _ in 0..20 {
            let started = Instant::now();
            from_memory = repo.fetch_add_pool(&identity, &names).await.unwrap();
            warm.push(started.elapsed());
        }
        warm.sort();
        let started = Instant::now();
        let from_query = single_query_pool(&pool, &identity, &names).await;
        let query_took = started.elapsed();
        let by_depth = repo.fetch_add_pool(&identity, &[]).await.unwrap().len();
        println!(
            "{letters}: {} rows ({} by name alone), warm min {:?} median {:?} max {:?}, single query {query_took:?}",
            from_memory.len(),
            from_memory.len() - by_depth,
            warm[0],
            warm[10],
            warm[19],
        );
        assert!(
            from_memory.len() > by_depth,
            "{letters}: no row came by name alone"
        );
        assert_eq!(from_memory, from_query, "{letters}");
    }
}

/// A deck the prototype built an Adds list for, as its brief says it.
#[derive(Deserialize)]
struct ProtoDeck {
    name: String,
    format: String,
    strategy_tags: Vec<String>,
    commanders: Vec<ProtoDeckCard>,
    size: usize,
    limit: usize,
    metrics: ProtoDeckMetrics,
    cards: Vec<ProtoDeckCard>,
}

/// A JSON object's entries in the order they are written.
fn ordered<'de, D, V>(deserializer: D) -> Result<Vec<(String, V)>, D::Error>
where
    D: serde::Deserializer<'de>,
    V: Deserialize<'de>,
{
    struct Pairs<V>(std::marker::PhantomData<V>);
    impl<'de, V: Deserialize<'de>> serde::de::Visitor<'de> for Pairs<V> {
        type Value = Vec<(String, V)>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("an object")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut map: A,
        ) -> Result<Self::Value, A::Error> {
            let mut pairs = Vec::new();
            while let Some(pair) = map.next_entry()? {
                pairs.push(pair);
            }
            Ok(pairs)
        }
    }
    deserializer.deserialize_map(Pairs(std::marker::PhantomData))
}

/// The numbers of a [`ProtoDeck`] the candidate step reads: copies by role, most first, and
/// the targets by the name the brief gives each.
#[derive(Deserialize)]
struct ProtoDeckMetrics {
    #[serde(deserialize_with = "ordered")]
    card_roles: Vec<(String, usize)>,
    card_targets: HashMap<String, ProtoDeckTarget>,
}

/// One target of a [`ProtoDeck`].
#[derive(Deserialize)]
struct ProtoDeckTarget {
    have: usize,
    target: i32,
}

/// One card of a [`ProtoDeck`]. A commander has no quantity.
#[derive(Deserialize)]
struct ProtoDeckCard {
    name: String,
    cost: String,
    mana_value: f64,
    r#type: String,
    text: String,
    roles: Vec<String>,
    quantity: Option<u32>,
}

/// The list the prototype sent a model for one deck. Only the names and their order are read.
#[derive(Deserialize)]
struct ProtoListed {
    candidates: Vec<ProtoListedCard>,
}

/// One card of a [`ProtoListed`].
#[derive(Deserialize)]
struct ProtoListedCard {
    name: String,
}

/// One deck of the comparison with the prototype: its brief, the list the prototype built from
/// it, and the play data the prototype read for its commander, where it had some.
struct ParityDeck {
    name: &'static str,
    brief: &'static str,
    listed: &'static str,
    plays: Option<&'static str>,
}

/// Two decks whose commanders have play data and one whose commander has none, so its list
/// goes by rank.
const PARITY_DECKS: [ParityDeck; 3] = [
    ParityDeck {
        name: "isshin",
        brief: include_str!("fixtures/tune/isshin.brief.json"),
        listed: include_str!("fixtures/tune/adds_3.isshin.candidates.json"),
        plays: Some(include_str!("fixtures/tune/adds_3.isshin.plays.json")),
    },
    ParityDeck {
        name: "themberchaud",
        brief: include_str!("fixtures/tune/themberchaud.brief.json"),
        listed: include_str!("fixtures/tune/adds_3.themberchaud.candidates.json"),
        plays: Some(include_str!("fixtures/tune/adds_3.themberchaud.plays.json")),
    },
    ParityDeck {
        name: "arcanemaelstrom",
        brief: include_str!("fixtures/tune/arcanemaelstrom.brief.json"),
        listed: include_str!("fixtures/tune/adds_3.arcanemaelstrom.candidates.json"),
        plays: None,
    },
];

/// Where a compared deck's play data comes from.
#[derive(Clone, Copy)]
enum PlayData {
    /// The payload the prototype read, stored beside the deck.
    Prototype,
    /// The catalog's own row for the commander, as a run reads it.
    Catalog,
}

/// A prototype brief as the [`Brief`] the candidate step reads: its cards and commanders, its
/// tags, its size, its copies by role and its targets. The curve and the type counts, which
/// that step never reads, are left empty.
fn parity_brief(json: &str) -> Brief {
    let proto: ProtoDeck = serde_json::from_str(json).unwrap();
    // A target at the format's starting number counts as one the player never chose.
    let kinds = [
        (TargetKind::Lands, 37),
        (TargetKind::Ramp, 10),
        (TargetKind::Draw, 10),
        (TargetKind::Removal, 8),
        (TargetKind::Wipes, 3),
    ];
    let card_targets = kinds
        .into_iter()
        .filter_map(|(kind, default)| {
            let target = proto.metrics.card_targets.get(target_name(kind))?;
            Some(BriefTarget {
                kind,
                have: target.have,
                target: target.target,
                source: if target.target == default {
                    TargetSource::Default
                } else {
                    TargetSource::Player
                },
            })
        })
        .collect();
    Brief {
        name: proto.name,
        tags: proto.strategy_tags,
        format: proto.format,
        commanders: proto
            .commanders
            .into_iter()
            .map(|card| BriefCommander {
                name: card.name,
                cost: card.cost,
                mana_value: card.mana_value,
                type_line: card.r#type,
                text: card.text,
                roles: card.roles,
            })
            .collect(),
        size: proto.size,
        limit: Some(proto.limit),
        metrics: BriefMetrics {
            mana_curve: [0; 7],
            average_mana_value: 0.0,
            types: Vec::new(),
            card_roles: proto.metrics.card_roles,
            card_targets,
        },
        commander_decks: 0,
        cards: proto
            .cards
            .into_iter()
            .map(|card| BriefCard {
                scryfall_data_id: Uuid::nil(),
                name: card.name,
                cost: card.cost,
                mana_value: card.mana_value,
                type_line: card.r#type,
                text: card.text,
                roles: card.roles,
                quantity: card.quantity.unwrap_or(1),
                played_in_percent: None,
                play: None,
                size: None,
            })
            .collect(),
    }
}

/// The colors of `commanders` in the catalog, one letter each in WUBRG order.
async fn catalog_identity(pool: &PgPool, commanders: &[String]) -> Vec<String> {
    let found: Vec<Vec<String>> =
        sqlx::query_scalar("SELECT color_identity FROM scryfall_data WHERE name = ANY ($1)")
            .bind(commanders)
            .fetch_all(pool)
            .await
            .unwrap();
    let all = ["W", "U", "B", "R", "G"].into_iter();
    all.filter(|letter| found.iter().flatten().any(|color| color == letter))
        .map(String::from)
        .collect()
}

/// The catalog's play data for the commander named `commander`, where it has a row.
async fn catalog_plays(pool: &PgPool, commander: &str) -> Option<SynergyPayload> {
    let payload: Option<serde_json::Value> = sqlx::query_scalar(
        "SELECT cs.payload FROM scryfall_data s
         JOIN commander_synergy cs ON cs.oracle_id = s.oracle_id
         WHERE s.name = $1 LIMIT 1",
    )
    .bind(commander)
    .fetch_optional(pool)
    .await
    .unwrap();
    payload.and_then(|payload| serde_json::from_value(payload).ok())
}

/// The names the candidate step lists for `deck` from the catalog behind `pool`, in order,
/// then the log of how the list was built.
async fn listed_names(pool: &PgPool, deck: &ParityDeck, data: PlayData) -> (Vec<String>, String) {
    let repo = Postgres::from_pool(pool.clone());
    let mut brief = parity_brief(deck.brief);
    let commanders: Vec<String> = brief
        .commanders
        .iter()
        .map(|card| card.name.clone())
        .collect();
    let payload = match data {
        PlayData::Prototype => deck.plays.map(|json| serde_json::from_str(json).unwrap()),
        PlayData::Catalog => catalog_plays(pool, commanders.first().unwrap()).await,
    };
    let plays = payload.as_ref().map_or_default(brief::plays);
    brief.commander_decks = payload
        .iter()
        .flat_map(|payload| &payload.lists)
        .flat_map(|list| &list.cards)
        .filter_map(|card| u64::try_from(card.potential_decks?).ok())
        .max()
        .unwrap_or(0);
    let identity = catalog_identity(pool, &commanders).await;
    let mut names: Vec<String> = plays.keys().cloned().collect();
    names.sort_unstable();
    let cards = repo.fetch_add_pool(&identity, &names).await.unwrap();
    let listed = candidates::mix(&brief, &cards, &plays, &identity, LIST_SIZE);
    let names = listed.candidates.into_iter().map(|row| row.card.name);
    (names.collect(), listed.log.join(" | "))
}

/// Compares the list of every [`PARITY_DECKS`] deck with the prototype's, prints the first ten
/// places that differ for each, and fails if any deck differs.
async fn compare_with_the_prototype(data: PlayData) {
    let url = std::env::var("WORKSHOP_POOL_CATALOG_URL").unwrap();
    let pool = PgPool::connect(&url).await.unwrap();
    let mut differing = Vec::new();
    for deck in &PARITY_DECKS {
        let proto: ProtoListed = serde_json::from_str(deck.listed).unwrap();
        let want: Vec<String> = proto.candidates.into_iter().map(|card| card.name).collect();
        let (got, log) = listed_names(&pool, deck, data).await;
        println!("{}: {log}", deck.name);
        let places = want.len().max(got.len());
        let none = String::from("(nothing)");
        let apart: Vec<String> = (0..places)
            .filter(|at| want.get(*at) != got.get(*at))
            .map(|at| {
                let want = want.get(at).unwrap_or(&none);
                let got = got.get(at).unwrap_or(&none);
                format!(
                    "place {}: the prototype has {want}, the server has {got}",
                    at + 1
                )
            })
            .collect();
        let only_proto: Vec<&String> = want.iter().filter(|name| !got.contains(name)).collect();
        let only_server: Vec<&String> = got.iter().filter(|name| !want.contains(name)).collect();
        println!(
            "{}: {} of {places} places differ; only the prototype lists {only_proto:?}; only the server lists {only_server:?}",
            deck.name,
            apart.len(),
        );
        for line in apart.iter().take(10) {
            println!("  {line}");
        }
        if !apart.is_empty() {
            differing.push(deck.name);
        }
    }
    assert!(
        differing.is_empty(),
        "the list differs from the prototype's for {differing:?}"
    );
}

/// The list a model picks from is the prototype's, name for name and in order, when the pool
/// comes from a whole card catalog and the play data is what the prototype read. Reads the
/// catalog's address from `WORKSHOP_POOL_CATALOG_URL` and writes nothing to it.
#[tokio::test]
#[ignore = "passes only on the prototype's own card catalog, whose ranks and legalities the dev catalog doesn't share: set WORKSHOP_POOL_CATALOG_URL"]
async fn on_a_full_catalog_the_list_is_the_prototypes_given_its_play_data() {
    compare_with_the_prototype(PlayData::Prototype).await;
}

/// The same comparison with the catalog's own play data for each commander, which is every
/// input a run reads. It holds only on a catalog whose play data is the prototype's.
#[tokio::test]
#[ignore = "passes only on the prototype's own card catalog with the play data the prototype read loaded into commander_synergy, which neither the dev catalog nor the harness one holds: set WORKSHOP_POOL_CATALOG_URL"]
async fn on_a_full_catalog_the_list_is_the_prototypes_with_the_catalogs_play_data() {
    compare_with_the_prototype(PlayData::Catalog).await;
}
