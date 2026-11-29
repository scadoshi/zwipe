//! A pasted card list into the collection against a real database: a name alone lands the card's
//! default printing, a `(SET) number` lands that printing, a double-faced card's front face finds
//! the card, a token with one printing lands as an export's would, and a line nothing matches is
//! listed with its line number while the rest lands. Add and replace work as an export's do.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    reason = "a test: helpers outside #[test] fns unwrap, and a panic is the failure report"
)]

mod common;

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicU8, Ordering};

use axum::http::{Method, StatusCode};
use common::{CardFixture, TestApp, card, seed_cards};
use serde_json::{Value, json};
use uuid::Uuid;
use zwipe_core::http::paths::IMPORT_COLLECTION_LIST_ROUTE;

/// Each import's own address, so the per-address limit never bites.
static PEER: AtomicU8 = AtomicU8::new(1);

fn peer() -> SocketAddr {
    let n = PEER.fetch_add(1, Ordering::Relaxed);
    SocketAddr::new(IpAddr::V4(Ipv4Addr::new(13, 0, 0, n.max(1))), 42000)
}

struct Cards {
    sol_old: CardFixture,
    sol_new: CardFixture,
    bolt: CardFixture,
    delver: CardFixture,
}

async fn seeded(pool: &sqlx::PgPool) -> Cards {
    seeded_with_treasure(pool).await.0
}

/// The cards, and a Treasure token with one printing.
async fn seeded_with_treasure(pool: &sqlx::PgPool) -> (Cards, CardFixture) {
    let sol_oracle = Some(Uuid::from_u128(0x501));
    let treasure = card("Treasure").layout("token");
    let cards = Cards {
        sol_old: card("Sol Ring")
            .oracle(sol_oracle)
            .set("c21", "Commander 2021")
            .collector_number("263"),
        sol_new: card("Sol Ring")
            .oracle(sol_oracle)
            .set("fdn", "Foundations")
            .collector_number("10"),
        bolt: card("Lightning Bolt")
            .set("m10", "Magic 2010")
            .collector_number("146"),
        delver: card("Delver of Secrets // Insectile Aberration")
            .set("isd", "Innistrad")
            .collector_number("51"),
    };
    seed_cards(
        pool,
        &[
            cards.sol_old.clone(),
            cards.sol_new.clone(),
            cards.bolt.clone(),
            cards.delver.clone(),
            treasure.clone(),
        ],
    )
    .await;
    (cards, treasure)
}

async fn import(app: &TestApp, token: Option<&str>, text: &str, mode: &str) -> (StatusCode, Value) {
    app.send_from(
        peer(),
        Method::POST,
        IMPORT_COLLECTION_LIST_ROUTE,
        Some(json!({ "text": text, "mode": mode })),
        token,
    )
    .await
}

/// The caller's collection as `(printing, finish, copies)`, sorted.
async fn rows(pool: &sqlx::PgPool, user_id: &str) -> Vec<(Uuid, String, i32)> {
    sqlx::query_as(
        "SELECT scryfall_data_id, finish, quantity FROM collection_cards \
         WHERE user_id = $1 ORDER BY scryfall_data_id, finish",
    )
    .bind(user_id.parse::<Uuid>().unwrap())
    .fetch_all(pool)
    .await
    .unwrap()
}

/// The printing the card search shows for `oracle_id`: its default.
async fn default_printing(pool: &sqlx::PgPool, oracle_id: Uuid) -> Uuid {
    sqlx::query_scalar("SELECT id FROM latest_cards WHERE oracle_id = $1")
        .bind(oracle_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn a_list_lands_names_on_their_default_printing_and_lists_what_didnt(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (c, treasure) = seeded_with_treasure(&pool).await;
    let (token, uid) = app.register("paster").await;
    let text = "4 Sol Ring\n\n2x lightning bolt\n1 Delver of Secrets\n3 Treasure\n1 Not A Card\n10000 Sol Ring\n";

    let (status, summary) = import(&app, Some(&token), text, "add").await;

    assert_eq!(status, StatusCode::OK, "{summary}");
    assert_eq!(
        summary,
        json!({
            "source": "list", "rows": 6, "added": 4, "updated": 0, "removed": 0, "cards": 10,
            "capped": 0,
            "unmatched": [
                { "line": 6, "name": "Not A Card", "set": null, "reason": "unknown_printing" },
                { "line": 7, "name": "Sol Ring", "set": null, "reason": "bad_quantity" },
            ],
            "unmatched_total": 2,
        })
    );
    let sol = default_printing(&pool, c.sol_old.oracle_id().unwrap()).await;
    let mut want = vec![
        (sol, "nonfoil".to_owned(), 4),
        (c.bolt.id(), "nonfoil".to_owned(), 2),
        (c.delver.id(), "nonfoil".to_owned(), 1),
        (treasure.id(), "nonfoil".to_owned(), 3),
    ];
    want.sort();
    assert_eq!(
        rows(&pool, &uid).await,
        want,
        "Sol Ring's two printings: the default; Delver by its front face; the token by its one printing"
    );
}

#[sqlx::test]
async fn a_set_and_number_after_the_name_lands_that_printing(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let c = seeded(&pool).await;
    let (token, uid) = app.register("printer").await;
    let sol = default_printing(&pool, c.sol_old.oracle_id().unwrap()).await;
    let (other, set, number) = if sol == c.sol_old.id() {
        (&c.sol_new, "FDN", "10")
    } else {
        (&c.sol_old, "C21", "263")
    };
    let text = format!("1 Sol Ring ({set}) {number}");

    let (status, summary) = import(&app, Some(&token), &text, "add").await;

    assert_eq!(status, StatusCode::OK, "{summary}");
    assert_eq!(
        rows(&pool, &uid).await,
        [(other.id(), "nonfoil".to_owned(), 1)],
        "the printing the line names, not the default"
    );
}

#[sqlx::test]
async fn add_sums_and_replace_makes_the_collection_the_list(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let c = seeded(&pool).await;
    let (token, uid) = app.register("replacer").await;
    let (status, _) = import(&app, Some(&token), "1 Lightning Bolt\n2 Sol Ring", "add").await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = import(&app, Some(&token), "3 Lightning Bolt", "add").await;
    assert_eq!(status, StatusCode::OK);
    let sol = default_printing(&pool, c.sol_old.oracle_id().unwrap()).await;
    let mut want = vec![
        (c.bolt.id(), "nonfoil".to_owned(), 4),
        (sol, "nonfoil".to_owned(), 2),
    ];
    want.sort();
    assert_eq!(rows(&pool, &uid).await, want, "an add sums copies");

    let (status, summary) = import(&app, Some(&token), "1 Lightning Bolt", "replace").await;
    assert_eq!(status, StatusCode::OK, "{summary}");
    assert_eq!(summary["removed"], json!(1), "{summary}");
    assert_eq!(
        rows(&pool, &uid).await,
        [(c.bolt.id(), "nonfoil".to_owned(), 1)],
        "a replace leaves only the list"
    );
}

#[sqlx::test]
async fn a_list_needs_a_session_and_a_card_line(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let _ = seeded(&pool).await;
    let (token, uid) = app.register("empty").await;

    let (status, _) = import(&app, None, "1 Sol Ring", "add").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, body) = import(&app, Some(&token), "  \n// a note\n", "add").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let (status, body) = import(&app, Some(&token), "1 Not A Card", "add").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(
        rows(&pool, &uid).await.is_empty(),
        "nothing landed from a refused list"
    );
}

#[sqlx::test]
async fn a_list_import_sent_again_with_its_id_answers_the_first_result(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let c = seeded(&pool).await;
    let (token, uid) = app.register("repeater").await;
    let request_id = Uuid::new_v4();
    let send = || {
        app.send_from(
            peer(),
            Method::POST,
            IMPORT_COLLECTION_LIST_ROUTE,
            Some(json!({ "text": "2 Lightning Bolt", "mode": "add", "request_id": request_id })),
            Some(&token),
        )
    };

    let (first, one) = send().await;
    let (again, two) = send().await;

    assert_eq!((first, again), (StatusCode::OK, StatusCode::OK));
    assert_eq!(one, two, "the repeat answers the first import");
    assert_eq!(
        rows(&pool, &uid).await,
        [(c.bolt.id(), "nonfoil".to_owned(), 2)],
        "its copies landed once"
    );
}

#[sqlx::test]
async fn a_set_and_number_the_catalog_lacks_is_listed_not_guessed(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let c = seeded(&pool).await;
    let (token, uid) = app.register("unknownset").await;

    let (status, summary) = import(
        &app,
        Some(&token),
        "1 Lightning Bolt (ZZZ) 999\n1 Lightning Bolt (M10) 146",
        "add",
    )
    .await;

    assert_eq!(status, StatusCode::OK, "{summary}");
    assert_eq!(
        summary["unmatched"],
        json!([{ "line": 1, "name": "Lightning Bolt", "set": "zzz", "reason": "unknown_printing" }]),
        "{summary}"
    );
    assert_eq!(
        rows(&pool, &uid).await,
        [(c.bolt.id(), "nonfoil".to_owned(), 1)],
        "only the line whose printing exists lands"
    );
}

#[sqlx::test]
async fn a_finish_marker_lands_only_a_finish_the_printing_comes_in(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let nonfoil_only = card("Arcane Signet").finishes(&["nonfoil"]);
    let foil_only = card("Fblthp").finishes(&["foil"]);
    let every = card("Sol Ring").finishes(&["nonfoil", "foil", "etched"]);
    seed_cards(
        &pool,
        &[nonfoil_only.clone(), foil_only.clone(), every.clone()],
    )
    .await;
    let (token, uid) = app.register("finisher").await;

    let (status, summary) = import(
        &app,
        Some(&token),
        "1 Arcane Signet *E*\n1 Fblthp\n1 Sol Ring *E*",
        "add",
    )
    .await;

    assert_eq!(status, StatusCode::OK, "{summary}");
    let mut want = vec![
        (nonfoil_only.id(), "nonfoil".to_owned(), 1),
        (foil_only.id(), "foil".to_owned(), 1),
        (every.id(), "etched".to_owned(), 1),
    ];
    want.sort();
    assert_eq!(
        rows(&pool, &uid).await,
        want,
        "etched on a nonfoil-only printing lands nonfoil; a foil-only printing lands foil"
    );
}

#[sqlx::test]
async fn copies_past_the_cap_are_held_there_and_counted(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let c = seeded(&pool).await;
    let (token, uid) = app.register("capper").await;

    let (status, summary) = import(
        &app,
        Some(&token),
        "6000 Lightning Bolt\n5000 Lightning Bolt\n2 Delver of Secrets",
        "add",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{summary}");
    assert_eq!(summary["capped"], json!(1), "{summary}");
    let (status, summary) = import(&app, Some(&token), "1 Delver of Secrets", "add").await;
    assert_eq!(status, StatusCode::OK, "{summary}");
    assert_eq!(summary["capped"], json!(0), "under the cap: {summary}");
    let (status, summary) = import(&app, Some(&token), "1 Lightning Bolt", "add").await;
    assert_eq!(status, StatusCode::OK, "{summary}");
    assert_eq!(
        summary["capped"],
        json!(1),
        "the collection's 9,999 and one more: {summary}"
    );
    let mut want = vec![
        (c.bolt.id(), "nonfoil".to_owned(), 9_999),
        (c.delver.id(), "nonfoil".to_owned(), 3),
    ];
    want.sort();
    assert_eq!(rows(&pool, &uid).await, want);
}
