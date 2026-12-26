//! Repo-level card tests: the SQL whose logic doesn't surface cleanly through
//! HTTP. Constructs `Postgres::from_pool(pool)` and calls `CardRepository` methods
//! directly (no router). Covers the default synergy ordering, the
//! `card_signal_rollup` math, and the deck-aware serve's NULL-`oracle_id`
//! handling (`NULL || seed` must not null the shuffle key).
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    reason = "a test: helpers outside #[test] fns unwrap, and a panic is the failure report"
)]

mod common;

use std::collections::{BTreeMap, HashMap};

use common::{card, refresh_card_views, seed_cards};
use serde_json::json;
use uuid::Uuid;
use zwipe::domain::card::ports::{CardRepository, DeckServeContext};
use zwipe::domain::deck::models::deck::role_lifts::{BoardCounts, Shortfalls, SwipeOutcome};
use zwipe::domain::deck::ports::DeckRepository;
use zwipe::outbound::sqlx::postgres::Postgres;
use zwipe_core::domain::card::scryfall_data::universe;
use zwipe_core::domain::card::search_card::card_filter::CardQuery;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::deck::requests::get_deck_profile::GetDeckProfile;

/// A default `CardQuery`: no criteria, no explicit sort (so the synergy /
/// popularity ordering is the one under test).
fn default_query() -> CardQuery {
    serde_json::from_value(json!({})).unwrap()
}

async fn insert_signal(
    pool: &sqlx::PgPool,
    commander: Uuid,
    card_oracle: Uuid,
    shown: i64,
    added: i64,
    maybed: i64,
    removed: i64,
) {
    sqlx::query(
        "INSERT INTO commander_card_signal \
         (commander_oracle_id, card_oracle_id, shown, added, maybed, removed) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(commander)
    .bind(card_oracle)
    .bind(shown)
    .bind(added)
    .bind(maybed)
    .bind(removed)
    .execute(pool)
    .await
    .unwrap();
}

/// The rollup collapses every commander's rows for a card into one net/shown
/// pair: `net = Σ(added + 0.5·maybed − removed)`, `shown = Σ shown`.
#[sqlx::test]
async fn card_signal_rollup_math(pool: sqlx::PgPool) {
    let card_oracle = Uuid::from_u128(0xca2d);
    let c1 = Uuid::from_u128(0xc001);
    let c2 = Uuid::from_u128(0xc002);

    // c1: 4 + 0.5*2 - 1 = 4.0 over 10 shown; c2: 1 + 0 - 0 = 1.0 over 5 shown.
    insert_signal(&pool, c1, card_oracle, 10, 4, 2, 1).await;
    insert_signal(&pool, c2, card_oracle, 5, 1, 0, 0).await;
    // a different card, to prove the GROUP BY isolates rows
    insert_signal(&pool, c1, Uuid::from_u128(0xbeef), 3, 3, 0, 0).await;

    refresh_card_views(&pool).await;

    let (net, shown): (f64, f64) =
        sqlx::query_as("SELECT net, shown FROM card_signal_rollup WHERE card_oracle_id = $1")
            .bind(card_oracle)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(net, 5.0, "net = (4 + 1 - 1) + (1)");
    assert_eq!(shown, 15.0, "shown = 10 + 5");

    // the isolated card carries only its own row
    let (net2, shown2): (f64, f64) =
        sqlx::query_as("SELECT net, shown FROM card_signal_rollup WHERE card_oracle_id = $1")
            .bind(Uuid::from_u128(0xbeef))
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((net2, shown2), (3.0, 3.0));
}

/// With no deck seed, the deck-aware serve is pure score order: scored cards by
/// synergy score descending, unscored cards anchored below the floor
/// (`UNSCORED_ANCHOR`). No banding, no shuffle: deterministic.
#[sqlx::test]
async fn synergy_ordering_scored_before_unscored(pool: sqlx::PgPool) {
    seed_cards(
        &pool,
        &[
            card("Alpha Card").mono("R"),
            card("Bravo Card").mono("R"),
            card("Zeta Card").mono("R"), // unscored
        ],
    )
    .await;

    // keys are LOWER(name); Zeta is absent so it takes the anchor.
    let scores = json!({ "alpha card": 5.0, "bravo card": 1.0 });
    let repo = Postgres::from_pool(pool.clone());

    let served = repo
        .search_scryfall_data_deck_aware(
            &default_query(),
            DeckServeContext {
                synergy_scores: Some(&scores),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let names: Vec<&str> = served.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, vec!["Alpha Card", "Bravo Card", "Zeta Card"]);
}

/// `exclude_oracle_ids` drops a card from the deck-aware serve (the deck's own
/// cards must not be re-served).
#[sqlx::test]
async fn deck_aware_serve_excludes_oracle_ids(pool: sqlx::PgPool) {
    let keep = card("Keeper").mono("R");
    let drop = card("Dropped").mono("R");
    let drop_oracle = drop.oracle_id().unwrap();
    seed_cards(&pool, &[keep, drop]).await;

    let scores = json!({});
    let repo = Postgres::from_pool(pool.clone());
    let served = repo
        .search_scryfall_data_deck_aware(
            &default_query(),
            DeckServeContext {
                exclude_oracle_ids: &[drop_oracle],
                synergy_scores: Some(&scores),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let names: Vec<&str> = served.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["Keeper"],
        "excluded oracle_id must not be served"
    );
}

/// Regression (2026-07-06): a card with a NULL `oracle_id` must survive the
/// deck-seeded banded shuffle. The shuffle key is
/// `hashtext(COALESCE(oracle_id::text, '') || seed)`; before the COALESCE,
/// `NULL || seed` nulled the key and mis-ordered/hid these cards. Here we assert
/// the NULL-oracle card is still served, the whole set comes back, and the
/// order is deterministic for a fixed deck seed.
#[sqlx::test]
async fn null_oracle_card_survives_deck_aware_shuffle(pool: sqlx::PgPool) {
    seed_cards(
        &pool,
        &[
            card("Real One").mono("R"),
            card("Null Oracle").mono("R").oracle(None),
            card("Real Two").mono("R"),
            card("Real Three").mono("R"),
        ],
    )
    .await;

    let scores = json!({});
    let deck = Uuid::from_u128(0xdec0);
    let repo = Postgres::from_pool(pool.clone());
    let q = default_query();

    let first = repo
        .search_scryfall_data_deck_aware(
            &q,
            DeckServeContext {
                deck_id: Some(deck),
                synergy_scores: Some(&scores),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let names: Vec<&str> = first.iter().map(|s| s.name.as_str()).collect();

    assert_eq!(
        first.len(),
        4,
        "all four cards served, none dropped: {names:?}"
    );
    assert!(
        names.contains(&"Null Oracle"),
        "NULL-oracle card must be served: {names:?}"
    );

    // deterministic for a fixed (deck, day) seed
    let second = repo
        .search_scryfall_data_deck_aware(
            &q,
            DeckServeContext {
                deck_id: Some(deck),
                synergy_scores: Some(&scores),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let names2: Vec<&str> = second.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, names2, "same deck seed must yield the same order");
}

/// A deck's selected oracle tags lift matching cards within the
/// synergy serve. Both cards are unscored (equal base), so the otag term is the
/// only differentiator, and with no selected otags the term is dormant and the
/// name tiebreak wins (the zero-regression / revert guarantee).
#[sqlx::test]
async fn deck_oracle_tags_lift_matching_cards(pool: sqlx::PgPool) {
    seed_cards(
        &pool,
        &[
            // Alphabetically first, so it leads on the name tiebreak absent otags.
            card("Aaa Plain").mono("R"),
            card("Zzz Removal").mono("R").oracle_tags(&["spot-removal"]),
        ],
    )
    .await;

    // Empty score map: both cards take the unscored anchor, so base + signal are
    // equal and the otag term alone decides the order.
    let scores = json!({});
    let repo = Postgres::from_pool(pool.clone());

    // With the deck's selected otag, the matching card is lifted to the front,
    // overriding the alphabetical tiebreak.
    let served = repo
        .search_scryfall_data_deck_aware(
            &default_query(),
            DeckServeContext {
                synergy_scores: Some(&scores),
                deck_oracle_tags: &["spot-removal".to_string()],
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let names: Vec<&str> = served.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["Zzz Removal", "Aaa Plain"],
        "otag-matching card should lead when the deck selected that otag"
    );

    // Zero-regression: no selected otags => the term is dormant and ordering
    // falls back to the name tiebreak (byte-identical to a serve without the term).
    let served = repo
        .search_scryfall_data_deck_aware(
            &default_query(),
            DeckServeContext {
                synergy_scores: Some(&scores),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let names: Vec<&str> = served.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["Aaa Plain", "Zzz Removal"],
        "no selected otags => name order, no otag lift"
    );
}

/// Production path: the otag term must reorder within the *banded /
/// wildcard* serve (`deck_id` present), not just the pure-score path. 30 unscored
/// cards; four otag-matching cards are named to sort last, so absent otags they
/// land in band 1 (off the 24-card first page). With the deck's selected otag
/// the `W_ORACLE_TAG` lift pulls them into band 0 and onto the first page. This
/// exercises the wildcard CTE's `push_score` ranking (the path real serves use).
#[sqlx::test]
async fn deck_oracle_tags_lift_matching_cards_in_banded_serve(pool: sqlx::PgPool) {
    let mut fixtures: Vec<_> = (1..=26)
        .map(|i| card(&format!("Aaa{i:02}")).mono("R"))
        .collect();
    for i in 1..=4 {
        fixtures.push(
            card(&format!("Zzz{i:02}"))
                .mono("R")
                .oracle_tags(&["spot-removal"]),
        );
    }
    seed_cards(&pool, &fixtures).await;

    // Empty score map => every card takes the unscored anchor, so the otag term
    // is the only thing that moves a card between bands.
    let scores = json!({});
    let repo = Postgres::from_pool(pool.clone());
    let deck = Uuid::from_u128(0xb4_0004);
    let q = default_query();

    let served_without = repo
        .search_scryfall_data_deck_aware(
            &q,
            DeckServeContext {
                deck_id: Some(deck),
                synergy_scores: Some(&scores),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let zzz_without = served_without
        .iter()
        .filter(|s| s.name.starts_with("Zzz"))
        .count();
    assert_eq!(
        zzz_without, 0,
        "absent otags, the otag cards sit in band 1, off the first page"
    );

    let served_with = repo
        .search_scryfall_data_deck_aware(
            &q,
            DeckServeContext {
                deck_id: Some(deck),
                synergy_scores: Some(&scores),
                deck_oracle_tags: &["spot-removal".to_string()],
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let zzz_with = served_with
        .iter()
        .filter(|s| s.name.starts_with("Zzz"))
        .count();
    assert!(
        zzz_with >= 1,
        "with the deck's selected otag, matching cards are lifted onto the first page (got {zzz_with})"
    );
}

/// MVP steering reads only the roles that should steer:
/// mainboard stars, deduped, with unstarred cards ignored. The serve term is a
/// flat overlap lift, so a role shared by two MVPs must appear once; a tally
/// here would silently double that role's weight. A non-mainboard star can't be
/// constructed at all now (`deck_cards_mvp_mainboard_only`); the import path
/// that used to strand one is covered in `import_atomicity.rs`.
#[sqlx::test]
async fn mvp_card_roles_are_mainboard_stars_deduped(pool: sqlx::PgPool) {
    let ramp = card("Ramp One").categories(&["ramp", "draw"]);
    let ramp2 = card("Ramp Two").categories(&["ramp"]);
    let side = card("Side Card").categories(&["wipe"]);
    let plain = card("Not Starred").categories(&["removal"]);
    // (scryfall id, oracle id, board, starred)
    let rows = [
        (ramp.id(), ramp.oracle_id().unwrap(), "deck", true),
        (ramp2.id(), ramp2.oracle_id().unwrap(), "deck", true),
        (side.id(), side.oracle_id().unwrap(), "maybeboard", false),
        (plain.id(), plain.oracle_id().unwrap(), "deck", false),
    ];
    seed_cards(&pool, &[ramp, ramp2, side, plain]).await;

    let user_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (username, email, password_hash) VALUES ('mvpsteer', 'mvpsteer@x.co', 'x') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let deck_id: Uuid = sqlx::query_scalar(
        "INSERT INTO decks (name, format, user_id) VALUES ('Steer', 'commander', $1) RETURNING id",
    )
    .bind(user_id)
    .fetch_one(&pool)
    .await
    .unwrap();

    for (sd_id, oracle_id, board, starred) in rows {
        sqlx::query(
            "INSERT INTO deck_cards (deck_id, scryfall_data_id, oracle_id, quantity, board, mvp_at)
             VALUES ($1, $2, $3, 1, $4, CASE WHEN $5 THEN now() ELSE NULL END)",
        )
        .bind(deck_id)
        .bind(sd_id)
        .bind(oracle_id)
        .bind(board)
        .bind(starred)
        .execute(&pool)
        .await
        .unwrap();
    }

    let repo = Postgres::from_pool(pool.clone());
    let request = GetDeckProfile { user_id, deck_id };
    let mut roles = repo.fetch_mvp_card_roles(&request).await.unwrap();
    roles.sort();

    // "ramp" is on both mainboard MVPs but must appear once; "wipe" sits on an
    // unstarred maybeboard card and "removal" on an unstarred mainboard card,
    // so neither steers.
    assert_eq!(roles, vec!["draw".to_string(), "ramp".to_string()]);
}

/// The `W_STEER` term lifts cards sharing a role with the deck's MVPs, and is
/// dormant when the deck has none. Mirrors the otag-lift test: an empty score
/// map puts both cards on the unscored anchor, so the steering term alone
/// decides the order and the alphabetical tiebreak shows when it is off.
#[sqlx::test]
async fn mvp_roles_lift_matching_cards(pool: sqlx::PgPool) {
    seed_cards(
        &pool,
        &[
            // Alphabetically first, so it leads absent any steering.
            card("Aaa Plain").mono("R"),
            card("Zzz Ramp").mono("R").categories(&["ramp"]),
        ],
    )
    .await;

    let scores = json!({});
    let repo = Postgres::from_pool(pool.clone());

    // Deck whose MVPs are ramp: the ramp card overtakes the alphabetical lead.
    let served = repo
        .search_scryfall_data_deck_aware(
            &default_query(),
            DeckServeContext {
                synergy_scores: Some(&scores),
                mvp_card_roles: &["ramp".to_string()],
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let names: Vec<&str> = served.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["Zzz Ramp", "Aaa Plain"],
        "a card sharing an MVP role should lead"
    );

    // No MVPs: the term is dormant and the plain alphabetical order returns.
    let served = repo
        .search_scryfall_data_deck_aware(
            &default_query(),
            DeckServeContext {
                synergy_scores: Some(&scores),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let names: Vec<&str> = served.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["Aaa Plain", "Zzz Ramp"],
        "a deck with no MVPs must order exactly as before"
    );
}

/// Names served to a deck with `context` on top of an empty score map, so every card sits on the
/// unscored anchor and the lifts alone decide the order.
async fn unscored_order(repo: &Postgres, context: DeckServeContext<'_>) -> Vec<String> {
    let scores = json!({});
    repo.search_scryfall_data_deck_aware(
        &default_query(),
        DeckServeContext {
            synergy_scores: Some(&scores),
            ..context
        },
    )
    .await
    .unwrap()
    .into_iter()
    .map(|card| card.name)
    .collect()
}

/// `W_SHORT` lifts what the deck is short on, the shorter kind first, lands included, and leaves
/// the order alone for a deck on pace.
#[sqlx::test]
async fn a_shortfall_lifts_matching_cards(pool: sqlx::PgPool) {
    seed_cards(
        &pool,
        &[
            card("Aaa Plain"),
            card("Bbb Removal").categories(&["removal"]),
            card("Ccc Land").type_line("Land"),
            card("Ddd Wipe").categories(&["wipe", "burn"]),
        ],
    )
    .await;
    let repo = Postgres::from_pool(pool);
    let short = Shortfalls {
        lands: 0.3,
        roles: BTreeMap::from([("removal".to_owned(), 0.1), ("wipe".to_owned(), 0.6)]),
    };
    let served = unscored_order(
        &repo,
        DeckServeContext {
            shortfalls: Some(&short),
            ..Default::default()
        },
    )
    .await;
    assert_eq!(served, ["Ddd Wipe", "Ccc Land", "Bbb Removal", "Aaa Plain"]);

    let on_pace = Shortfalls::default();
    let served = unscored_order(
        &repo,
        DeckServeContext {
            shortfalls: Some(&on_pace),
            role_leans: Some(&BTreeMap::new()),
            ..Default::default()
        },
    )
    .await;
    assert_eq!(
        served,
        ["Aaa Plain", "Bbb Removal", "Ccc Land", "Ddd Wipe"],
        "a deck on pace keeps the plain order"
    );
}

/// `W_LEAN` moves a role up or down with today's swipes, never lowers a card that fills a gap,
/// and gives way to a real shortfall.
#[sqlx::test]
async fn todays_swipes_lean_the_order(pool: sqlx::PgPool) {
    seed_cards(
        &pool,
        &[
            card("Aaa Burn").categories(&["burn"]),
            card("Bbb Removal And Burn").categories(&["removal", "burn"]),
            card("Ccc Plain"),
            card("Ddd Ramp").categories(&["ramp"]),
        ],
    )
    .await;
    let repo = Postgres::from_pool(pool);
    let leans = BTreeMap::from([("burn".to_owned(), -0.3), ("ramp".to_owned(), 0.3)]);
    let served = unscored_order(
        &repo,
        DeckServeContext {
            role_leans: Some(&leans),
            ..Default::default()
        },
    )
    .await;
    assert_eq!(
        served,
        ["Ddd Ramp", "Ccc Plain", "Bbb Removal And Burn", "Aaa Burn"],
        "up with ramp, down with burn, half as far down when burn is one role of two"
    );

    // The gap's lift alone (0.005) is smaller than the drop burn would bring (0.03), so the card
    // stays above the plain one only while its lean is held at 0.
    let slightly_short = Shortfalls {
        lands: 0.0,
        roles: BTreeMap::from([("removal".to_owned(), 0.01)]),
    };
    let served = unscored_order(
        &repo,
        DeckServeContext {
            shortfalls: Some(&slightly_short),
            role_leans: Some(&leans),
            ..Default::default()
        },
    )
    .await;
    assert_eq!(
        served,
        ["Ddd Ramp", "Bbb Removal And Burn", "Ccc Plain", "Aaa Burn"],
        "a card filling a gap is not lowered"
    );

    let short = Shortfalls {
        lands: 0.0,
        roles: BTreeMap::from([("removal".to_owned(), 0.3)]),
    };
    let served = unscored_order(
        &repo,
        DeckServeContext {
            shortfalls: Some(&short),
            role_leans: Some(&leans),
            ..Default::default()
        },
    )
    .await;
    assert_eq!(
        served.first().map(String::as_str),
        Some("Bbb Removal And Burn"),
        "a gap outweighs a lean: {served:?}"
    );
}

/// Everyone's swipes have no part in the order: a card the whole pool adds ranks no higher than
/// one it skips.
#[sqlx::test]
async fn pooled_swipes_leave_the_order_alone(pool: sqlx::PgPool) {
    let skipped = card("Aaa Skipped");
    let loved = card("Zzz Loved");
    let commander = Uuid::from_u128(0xc001);
    insert_signal(&pool, commander, skipped.oracle_id().unwrap(), 500, 0, 0, 0).await;
    insert_signal(&pool, commander, loved.oracle_id().unwrap(), 500, 500, 0, 0).await;
    seed_cards(&pool, &[skipped, loved]).await;
    let served = unscored_order(&Postgres::from_pool(pool), DeckServeContext::default()).await;
    assert_eq!(served, ["Aaa Skipped", "Zzz Loved"]);
}

/// A user with one Commander deck, for the reads behind the lifts.
async fn owner_and_deck(pool: &sqlx::PgPool) -> GetDeckProfile {
    let user_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (username, email, password_hash) VALUES ('lifts', 'lifts@x.co', 'x') RETURNING id",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    let deck_id: Uuid = sqlx::query_scalar(
        "INSERT INTO decks (name, format, user_id) VALUES ('Lifts', 'commander', $1) RETURNING id",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await
    .unwrap();
    GetDeckProfile { user_id, deck_id }
}

/// Puts `quantity` of a card on `board`, as if it joined `minutes_ago`.
async fn put_card(
    pool: &sqlx::PgPool,
    deck_id: Uuid,
    fixture: (Uuid, Uuid),
    board: &str,
    quantity: i32,
    minutes_ago: i32,
) {
    sqlx::query(
        "INSERT INTO deck_cards (deck_id, scryfall_data_id, oracle_id, quantity, board, created_at)
         VALUES ($1, $2, $3, $4, $5, TIMESTAMPTZ '2026-12-25 12:00:00+00' - make_interval(mins => $6))",
    )
    .bind(deck_id)
    .bind(fixture.0)
    .bind(fixture.1)
    .bind(quantity)
    .bind(board)
    .bind(minutes_ago)
    .execute(pool)
    .await
    .unwrap();
}

/// The counts are copies on the main board: a two-role card counts under both, and the
/// maybeboard is left out.
#[sqlx::test]
async fn board_counts_tally_main_board_copies(pool: sqlx::PgPool) {
    let forest = card("Forest").type_line("Basic Land \u{2014} Forest");
    let two_roles = card("Two Roles").categories(&["ramp", "draw"]);
    let ramp = card("Ramp").categories(&["ramp"]);
    let maybe = card("Maybe").categories(&["wipe"]);
    let ids = [&forest, &two_roles, &ramp, &maybe].map(|c| (c.id(), c.oracle_id().unwrap()));
    seed_cards(&pool, &[forest, two_roles, ramp, maybe]).await;
    let request = owner_and_deck(&pool).await;
    let repo = Postgres::from_pool(pool.clone());
    assert_eq!(
        repo.fetch_board_counts(&request).await.unwrap(),
        BoardCounts::default(),
        "an empty deck counts nothing"
    );

    for (fixture, board, quantity) in [
        (ids[0], "deck", 9),
        (ids[1], "deck", 1),
        (ids[2], "deck", 2),
        (ids[3], "maybeboard", 1),
    ] {
        put_card(&pool, request.deck_id, fixture, board, quantity, 0).await;
    }
    assert_eq!(
        repo.fetch_board_counts(&request).await.unwrap(),
        BoardCounts {
            cards: 12,
            lands: 9,
            roles: HashMap::from([("ramp".to_owned(), 3), ("draw".to_owned(), 1)]),
        }
    );

    let stranger = GetDeckProfile {
        user_id: Uuid::nil(),
        ..request
    };
    assert!(repo.fetch_board_counts(&stranger).await.is_err());
    assert!(repo.fetch_deck_swipes(&stranger, 50).await.is_err());
}

/// Adds are main board cards that joined alone and skips are skip suppressions, newest first up to
/// the limit. An import, a maybe and a removal are not swipes that steer, and a card with no role
/// takes no place in the limit.
#[sqlx::test]
async fn deck_swipes_leave_out_imports_maybes_and_removals(pool: sqlx::PgPool) {
    let fixtures = [
        card("Old Add").categories(&["draw"]),
        card("New Add").categories(&["ramp"]),
        card("Import One").categories(&["mill"]),
        card("Import Two").categories(&["mill"]),
        card("Maybe").categories(&["burn"]),
        card("Skipped").categories(&["wipe"]),
        card("Removed").categories(&["stax"]),
        card("Added Forest").type_line("Basic Land"),
        card("Skipped Plain"),
    ];
    let ids = fixtures
        .each_ref()
        .map(|c| (c.id(), c.oracle_id().unwrap()));
    seed_cards(&pool, &fixtures).await;
    let request = owner_and_deck(&pool).await;
    for (fixture, board, minutes_ago) in [
        (ids[0], "deck", 30),
        (ids[1], "deck", 10),
        (ids[2], "deck", 5),
        (ids[3], "deck", 5),
        (ids[4], "maybeboard", 2),
        (ids[7], "deck", 0),
    ] {
        put_card(&pool, request.deck_id, fixture, board, 1, minutes_ago).await;
    }
    for (fixture, source) in [(ids[5], "skip"), (ids[6], "removal"), (ids[8], "skip")] {
        sqlx::query(
            "INSERT INTO deck_card_suppressions (deck_id, oracle_id, source) VALUES ($1, $2, $3)",
        )
        .bind(request.deck_id)
        .bind(fixture.1)
        .bind(source)
        .execute(&pool)
        .await
        .unwrap();
    }

    let repo = Postgres::from_pool(pool);
    let swipes = async |limit: usize| {
        let mut found: Vec<(SwipeOutcome, Vec<String>)> = repo
            .fetch_deck_swipes(&request, limit)
            .await
            .unwrap()
            .into_iter()
            .map(|swipe| (swipe.outcome, swipe.roles))
            .collect();
        found.sort_by(|a, b| a.1.cmp(&b.1));
        found
    };
    let of = |outcome, role: &str| (outcome, vec![role.to_owned()]);
    assert_eq!(
        swipes(50).await,
        [
            of(SwipeOutcome::Added, "draw"),
            of(SwipeOutcome::Added, "ramp"),
            of(SwipeOutcome::Skipped, "wipe"),
        ]
    );
    assert_eq!(
        swipes(1).await,
        [
            of(SwipeOutcome::Added, "ramp"),
            of(SwipeOutcome::Skipped, "wipe"),
        ],
        "the newest of each"
    );
}

/// The `oou_sets` overlay inside `refresh_latest_cards` must make the table
/// exactly mirror zwipe-core's universe franchise codes: additions land,
/// removals prune, and the migration seed drifting from the const self-heals
/// on the next run.
#[sqlx::test]
async fn oou_sets_overlay_syncs_table_to_const(pool: sqlx::PgPool) {
    let repo = Postgres::from_pool(pool.clone());

    // Drift the seeded table both ways: a code the const doesn't carry, and a
    // real code gone missing.
    sqlx::query("INSERT INTO oou_sets (code) VALUES ('zzz')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM oou_sets WHERE code = 'spm'")
        .execute(&pool)
        .await
        .unwrap();

    repo.refresh_latest_cards().await.unwrap();

    let in_db: Vec<String> = sqlx::query_scalar("SELECT code FROM oou_sets ORDER BY code")
        .fetch_all(&pool)
        .await
        .unwrap();
    let mut expected: Vec<String> = universe::all_set_codes().map(str::to_string).collect();
    expected.sort();
    assert_eq!(in_db, expected, "oou_sets must mirror the const exactly");
}

/// The nightly refresh must not wait on readers. A plain `REFRESH MATERIALIZED
/// VIEW` needs an ACCESS EXCLUSIVE lock, so it queues behind any open read of
/// `latest_cards` and every later read queues behind it. The concurrent refresh
/// only conflicts with writers.
#[sqlx::test]
async fn refresh_latest_cards_runs_while_a_reader_holds_the_view(pool: sqlx::PgPool) {
    let repo = Postgres::from_pool(pool.clone());
    seed_cards(&pool, &[card("Lightning Bolt")]).await;

    let mut reader = pool.begin().await.unwrap();
    let _: i64 = sqlx::query_scalar("SELECT count(*) FROM latest_cards")
        .fetch_one(&mut *reader)
        .await
        .unwrap();

    let refreshed = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        repo.refresh_latest_cards(),
    )
    .await;
    reader.rollback().await.unwrap();
    assert!(
        refreshed.is_ok(),
        "refresh blocked behind an open read of latest_cards"
    );
    refreshed.unwrap().unwrap();
}

/// The in-universe ORDER BY tiebreaker: with two same-day printings of one
/// card, the pick must be the in-universe one, and an OOU-only card keeps its
/// OOU pick (all rows tie on the term). Also proves `printing_set_names`
/// aggregates both printings.
#[sqlx::test]
async fn latest_cards_pick_prefers_in_universe_printing(pool: sqlx::PgPool) {
    let oracle = Uuid::from_u128(0x0001);
    seed_cards(
        &pool,
        &[
            card("Universal Staple")
                .mono("R")
                .oracle(Some(oracle))
                .set("tst", "Test Set"),
            card("Universal Staple")
                .mono("R")
                .oracle(Some(oracle))
                .set("spm", "Marvel's Spider-Man"),
            card("Beyond Only")
                .mono("R")
                .set("spm", "Marvel's Spider-Man"),
        ],
    )
    .await;

    let (set_name, all_sets): (String, Vec<String>) = sqlx::query_as(
        "SELECT set_name, printing_set_names FROM latest_cards WHERE name = 'Universal Staple'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        set_name, "Test Set",
        "in-universe printing must win the pick"
    );
    let mut all_sets = all_sets;
    all_sets.sort();
    assert_eq!(all_sets, vec!["Marvel's Spider-Man", "Test Set"]);

    let beyond_pick: String =
        sqlx::query_scalar("SELECT set_name FROM latest_cards WHERE name = 'Beyond Only'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        beyond_pick, "Marvel's Spider-Man",
        "an OOU-only card keeps its OOU pick"
    );
}

/// Array-semantics set filters: include matches any printing's set (not just
/// the pick) and shows that set's printing, and exclude only hides a card when
/// EVERY printing's set is excluded (the Sol Ring / Secret Lair Drop shadowing
/// bug).
#[sqlx::test]
async fn set_filters_are_printing_aware(pool: sqlx::PgPool) {
    let oracle = Uuid::from_u128(0x0002);
    seed_cards(
        &pool,
        &[
            card("Universal Staple")
                .mono("R")
                .oracle(Some(oracle))
                .set("tst", "Test Set"),
            card("Universal Staple")
                .mono("R")
                .oracle(Some(oracle))
                .set("spm", "Marvel's Spider-Man"),
            card("Beyond Only")
                .mono("R")
                .set("spm", "Marvel's Spider-Man"),
        ],
    )
    .await;
    let repo = Postgres::from_pool(pool.clone());

    // Include: the staple's pick is Test Set, but its spm printing must match.
    let mut b = CardQueryBuilder::new();
    b.set_set_equals_any(vec!["Marvel's Spider-Man"]);
    let served = repo
        .search_scryfall_data(&b.build().unwrap())
        .await
        .unwrap();
    let mut names: Vec<&str> = served.iter().map(|s| s.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        vec!["Beyond Only", "Universal Staple"],
        "include must match any printing's set"
    );
    let staple = served
        .iter()
        .find(|s| s.name == "Universal Staple")
        .unwrap();
    assert_eq!(
        staple.set_name, "Marvel's Spider-Man",
        "include shows the filtered set's printing, not the view's pick"
    );

    // Exclude: the staple survives (it also exists in Test Set); the
    // spm-only card is gone.
    let mut b = CardQueryBuilder::new();
    b.set_set_excludes_any(vec!["Marvel's Spider-Man"]);
    let served = repo
        .search_scryfall_data(&b.build().unwrap())
        .await
        .unwrap();
    let names: Vec<&str> = served.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["Universal Staple"],
        "exclude must only hide cards with no printing left"
    );
}

/// Is promo: Yes is printing-aware like the Set filter: it matches a card with
/// any promo printing and shows that printing, and with a Set filter on it
/// needs a promo printing in a filtered set.
#[sqlx::test]
async fn promo_filter_is_printing_aware(pool: sqlx::PgPool) {
    let twin = Uuid::from_u128(0x0a1);
    let split = Uuid::from_u128(0x0a2);
    let twin_promo = card("Promo Twin")
        .oracle(Some(twin))
        .set("ppls", "Planeshift Promos")
        .promo(true);
    seed_cards(
        &pool,
        &[
            card("Promo Twin")
                .oracle(Some(twin))
                .set("pls", "Planeshift"),
            twin_promo.clone(),
            card("Only Promo").promo(true),
            card("Never Promo"),
            // A promo in one set and a plain printing in another.
            card("Split Card")
                .oracle(Some(split))
                .set("aaa", "Set A")
                .promo(true),
            card("Split Card").oracle(Some(split)).set("bbb", "Set B"),
        ],
    )
    .await;
    let repo = Postgres::from_pool(pool.clone());

    let mut b = CardQueryBuilder::new();
    b.set_promo(true);
    let served = repo
        .search_scryfall_data(&b.build().unwrap())
        .await
        .unwrap();
    let mut shown: Vec<(&str, bool)> = served.iter().map(|s| (s.name.as_str(), s.promo)).collect();
    shown.sort_unstable();
    assert_eq!(
        shown,
        vec![
            ("Only Promo", true),
            ("Promo Twin", true),
            ("Split Card", true)
        ],
        "every card with a promo printing, each shown as that promo"
    );
    let twin_shown = served.iter().find(|s| s.name == "Promo Twin").unwrap();
    assert_eq!(twin_shown.id, twin_promo.id());

    // Set B has only the plain printing of Split Card: no promo to show.
    let mut b = CardQueryBuilder::new();
    b.set_promo(true);
    b.set_set_equals_any(vec!["Set B"]);
    let served = repo
        .search_scryfall_data(&b.build().unwrap())
        .await
        .unwrap();
    assert!(served.is_empty(), "no promo printing in Set B: {served:?}");

    let mut b = CardQueryBuilder::new();
    b.set_promo(true);
    b.set_set_equals_any(vec!["Set A"]);
    let served = repo
        .search_scryfall_data(&b.build().unwrap())
        .await
        .unwrap();
    let shown: Vec<(&str, &str, bool)> = served
        .iter()
        .map(|s| (s.name.as_str(), s.set_name.as_str(), s.promo))
        .collect();
    assert_eq!(shown, vec![("Split Card", "Set A", true)]);
}

/// Is legal in: Any matches a card legal in either format, All only one legal
/// in both.
#[sqlx::test]
async fn legality_filter_matches_any_or_all(pool: sqlx::PgPool) {
    seed_cards(
        &pool,
        &[
            card("Both Formats").legal("commander").legal("modern"),
            card("Commander Only").legal("commander"),
            card("Neither"),
        ],
    )
    .await;
    let repo = Postgres::from_pool(pool.clone());
    let names = |served: Vec<zwipe_core::domain::card::scryfall_data::ScryfallData>| {
        let mut names: Vec<String> = served.into_iter().map(|s| s.name).collect();
        names.sort_unstable();
        names
    };

    let mut b = CardQueryBuilder::new();
    b.set_legalities_contains_any(["commander", "modern"]);
    let any = repo
        .search_scryfall_data(&b.build().unwrap())
        .await
        .unwrap();
    assert_eq!(names(any), vec!["Both Formats", "Commander Only"]);

    let mut b = CardQueryBuilder::new();
    b.set_legalities_contains_all(["commander", "modern"]);
    let all = repo
        .search_scryfall_data(&b.build().unwrap())
        .await
        .unwrap();
    assert_eq!(names(all), vec!["Both Formats"]);
}

/// The Universes Beyond serve setting: exclusion hides cards with no
/// in-universe printing, the franchise whitelist lets its cards back through,
/// and a card with any in-universe printing is never touched.
#[sqlx::test]
async fn universes_beyond_setting_filters_serve(pool: sqlx::PgPool) {
    let oracle = Uuid::from_u128(0x0003);
    seed_cards(
        &pool,
        &[
            card("Plain Card").mono("R"),
            card("Universal Staple")
                .mono("R")
                .oracle(Some(oracle))
                .set("tst", "Test Set"),
            card("Universal Staple")
                .mono("R")
                .oracle(Some(oracle))
                .set("spm", "Marvel's Spider-Man"),
            card("Beyond Only")
                .mono("R")
                .set("spm", "Marvel's Spider-Man"),
            card("Airbender Only")
                .mono("R")
                .set("tla", "Avatar: The Last Airbender"),
        ],
    )
    .await;
    let repo = Postgres::from_pool(pool.clone());
    let q = default_query();

    // Setting off: everything serves.
    let served = repo
        .search_scryfall_data_deck_aware(&q, DeckServeContext::default())
        .await
        .unwrap();
    assert_eq!(served.len(), 4, "off must serve all cards");

    // On with no whitelist: UB-only cards vanish, the staple stays (its pick
    // is the in-universe printing).
    let served = repo
        .search_scryfall_data_deck_aware(
            &q,
            DeckServeContext {
                exclude_universes_beyond: true,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let mut names: Vec<&str> = served.iter().map(|s| s.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, vec!["Plain Card", "Universal Staple"]);

    // On with Avatar whitelisted: the Avatar card returns, Marvel stays gone.
    let served = repo
        .search_scryfall_data_deck_aware(
            &q,
            DeckServeContext {
                exclude_universes_beyond: true,
                universes_beyond_exception_set_names: universe::exception_set_names(&[
                    "avatar-the-last-airbender".to_string(),
                ]),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let mut names: Vec<&str> = served.iter().map(|s| s.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        vec!["Airbender Only", "Plain Card", "Universal Staple"]
    );
}

/// The Secret Lair exception: a card that exists only as a triangle-stamped
/// Secret Lair printing (the `PlayStation` drop's Kratos, `SpongeBob`, Furby) is
/// hidden by the UB exclusion, and whitelisting Secret Lair brings it back.
/// Rescue-only semantics: in-universe Secret Lair cards were never hidden.
#[sqlx::test]
async fn secret_lair_exception_rescues_lair_only_ub_cards(pool: sqlx::PgPool) {
    seed_cards(
        &pool,
        &[
            card("Plain Card").mono("R"),
            card("Lair Crossover")
                .mono("R")
                .set("sld", "Secret Lair Drop")
                .stamp("triangle"),
            card("Lair In Universe")
                .mono("R")
                .set("sld", "Secret Lair Drop")
                .stamp("oval"),
        ],
    )
    .await;
    let repo = Postgres::from_pool(pool.clone());
    let q = default_query();

    // Exclusion on, no exceptions: only the triangle Lair card vanishes.
    let served = repo
        .search_scryfall_data_deck_aware(
            &q,
            DeckServeContext {
                exclude_universes_beyond: true,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let mut names: Vec<&str> = served.iter().map(|s| s.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, vec!["Lair In Universe", "Plain Card"]);

    // Secret Lair whitelisted: the crossover comes back.
    let served = repo
        .search_scryfall_data_deck_aware(
            &q,
            DeckServeContext {
                exclude_universes_beyond: true,
                universes_beyond_exception_set_names: universe::exception_set_names(&[
                    "secret-lair".to_string(),
                ]),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let mut names: Vec<&str> = served.iter().map(|s| s.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        vec!["Lair Crossover", "Lair In Universe", "Plain Card"]
    );
}
