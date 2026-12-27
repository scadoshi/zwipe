//! Import atomicity: ownership + card-limit check + upsert + replace reconcile
//! run in ONE transaction under a deck row lock (`FOR UPDATE`), so a failed
//! import leaves the deck exactly as it was and concurrent imports can't race
//! past the card limit (the old count-then-insert TOCTOU).
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    reason = "a test: helpers outside #[test] fns unwrap, and a panic is the failure report"
)]

use zwipe_core::http::paths::{deck_route, import_deck_cards_route, update_deck_card_route};
mod common;

use axum::http::StatusCode;
use common::{TestApp, card, seed_cards};
use serde_json::json;

/// Creates a verified user + a commander deck, returns `(token, deck_id)`.
async fn deck_for(app: &TestApp, username: &str) -> (String, String) {
    let (token, _) = app.register_verified(username).await;
    let deck_id = app
        .create_deck(&token, "Atomic Deck", "commander")
        .await
        .to_string();
    (token, deck_id)
}

/// An import's text: 99 copies, the most a card may hold, of each of `name 0` up to `count`.
fn lines(name: &str, count: usize) -> String {
    let lines: Vec<String> = (0..count).map(|n| format!("99 {name} {n}")).collect();
    lines.join("\n")
}

/// Sum of all card quantities in the deck, straight from the DB.
async fn total_quantity(pool: &sqlx::PgPool, deck_id: &str) -> i64 {
    let did: uuid::Uuid = deck_id.parse().unwrap();
    sqlx::query_scalar::<_, Option<i64>>("SELECT SUM(quantity) FROM deck_cards WHERE deck_id = $1")
        .bind(did)
        .fetch_one(pool)
        .await
        .unwrap()
        .unwrap_or(0)
}

#[sqlx::test]
async fn over_limit_import_writes_nothing(pool: sqlx::PgPool) {
    // The verified cap is 500 (all boards). An over-limit REPLACE import rolls
    // back entirely: no new cards land AND the pre-existing card survives, so a
    // failure never leaves a hybrid board.
    let app = TestApp::new(pool.clone());
    let (token, did) = deck_for(&app, "overlimit").await;
    let mut fixtures = vec![card("Lightning Bolt").mono("R").type_line("Instant")];
    fixtures.extend((0..6).map(|n| card(&format!("Land {n}")).type_line("Land")));
    seed_cards(&pool, &fixtures).await;

    let (status, r) = app
        .post(
            &import_deck_cards_route(did.parse().unwrap()),
            json!({ "text": "1 Lightning Bolt" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "seed import: {r}");

    let (status, r) = app
        .post(
            &import_deck_cards_route(did.parse().unwrap()),
            // 594 cards, 99 of each of six, the most a card may hold.
            json!({ "text": lines("Land", 6), "mode": "replace" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "limit: {r}");

    // Nothing changed: Bolt still there, no lands, total untouched.
    let (_, full) = app
        .get(&deck_route(did.parse().unwrap()), Some(&token))
        .await;
    let names: Vec<&str> = full["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["card"]["scryfall_data"]["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        vec!["Lightning Bolt"],
        "rollback left the deck as-is"
    );
    assert_eq!(total_quantity(&pool, &did).await, 1);
}

#[sqlx::test]
async fn replace_reconciles_only_boards_present_in_the_import(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, did) = deck_for(&app, "replacer").await;
    seed_cards(
        &pool,
        &[
            card("Lightning Bolt").mono("R").type_line("Instant"),
            card("Shock").mono("R").type_line("Instant"),
            card("Opt").mono("U").type_line("Instant"),
        ],
    )
    .await;

    let (status, r) = app
        .post(
            &import_deck_cards_route(did.parse().unwrap()),
            json!({ "text": "1 Lightning Bolt\n1 Shock" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "seed import: {r}");

    // Replace the deck board with Opt only: Bolt + Shock must go, Opt stays.
    let (status, r) = app
        .post(
            &import_deck_cards_route(did.parse().unwrap()),
            json!({ "text": "1 Opt", "mode": "replace" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "replace import: {r}");

    let (_, full) = app
        .get(&deck_route(did.parse().unwrap()), Some(&token))
        .await;
    let names: Vec<&str> = full["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["card"]["scryfall_data"]["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        vec!["Opt"],
        "deck board is exactly the imported list"
    );

    // An import where nothing resolves must not wipe anything.
    let (status, r) = app
        .post(
            &import_deck_cards_route(did.parse().unwrap()),
            json!({ "text": "1 Definitely Not A Real Card", "mode": "replace" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "empty replace: {r}");
    assert_eq!(
        total_quantity(&pool, &did).await,
        1,
        "nothing-resolved replace left the board alone"
    );
}

#[sqlx::test]
async fn add_mode_overlap_replaces_quantities(pool: sqlx::PgPool) {
    // Re-importing an oracle_id replaces its quantity (upsert), and the limit
    // math subtracts the overlap: 2 Bolt then 3 Bolt = 3 Bolt, not 5.
    let app = TestApp::new(pool.clone());
    let (token, did) = deck_for(&app, "overlapper").await;
    seed_cards(
        &pool,
        &[card("Lightning Bolt").mono("R").type_line("Instant")],
    )
    .await;

    for qty in [2, 3] {
        let (status, r) = app
            .post(
                &import_deck_cards_route(did.parse().unwrap()),
                json!({ "text": format!("{qty} Lightning Bolt") }),
                Some(&token),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "import {qty}: {r}");
    }
    assert_eq!(
        total_quantity(&pool, &did).await,
        3,
        "second import replaced the quantity"
    );
}

#[sqlx::test]
async fn foreign_deck_import_is_rejected_and_writes_nothing(pool: sqlx::PgPool) {
    // Over HTTP a foreign deck 404s at the importer's fetch_deck_profile
    // pre-check (existence-hiding). The repo-level FOR UPDATE ownership check
    // (Forbidden) sits behind it as defense-in-depth for any future caller
    // that skips the pre-check.
    let app = TestApp::new(pool.clone());
    let (_owner_token, did) = deck_for(&app, "importowner").await;
    let (attacker_token, _) = app.register("importattacker").await;
    seed_cards(
        &pool,
        &[card("Lightning Bolt").mono("R").type_line("Instant")],
    )
    .await;

    for text in ["1 Lightning Bolt", "1 Definitely Not A Real Card"] {
        let (status, _) = app
            .post(
                &import_deck_cards_route(did.parse().unwrap()),
                json!({ "text": text }),
                Some(&attacker_token),
            )
            .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "foreign deck hidden: {text}");
    }
    assert_eq!(total_quantity(&pool, &did).await, 0);
}

#[sqlx::test]
async fn concurrent_imports_cannot_race_past_the_limit(pool: sqlx::PgPool) {
    // Two imports, each under the 500 cap alone (297 + 297), jointly over it.
    // The FOR UPDATE deck lock serializes them: exactly one succeeds, and the
    // deck never exceeds the cap.
    let app = TestApp::new(pool.clone());
    let (token, did) = deck_for(&app, "racer").await;
    let fixtures: Vec<_> = ["Isle", "Peak"]
        .iter()
        .flat_map(|name| (0..3).map(move |n| card(&format!("{name} {n}")).type_line("Land")))
        .collect();
    seed_cards(&pool, &fixtures).await;

    let path = import_deck_cards_route(did.parse().unwrap());
    let a = app.post(&path, json!({ "text": lines("Isle", 3) }), Some(&token));
    let b = app.post(&path, json!({ "text": lines("Peak", 3) }), Some(&token));
    let ((status_a, ra), (status_b, rb)) = tokio::join!(a, b);

    let oks = [status_a, status_b]
        .iter()
        .filter(|s| **s == StatusCode::OK)
        .count();
    let limits = [status_a, status_b]
        .iter()
        .filter(|s| **s == StatusCode::UNPROCESSABLE_ENTITY)
        .count();
    assert_eq!(
        (oks, limits),
        (1, 1),
        "one import lands, one hits the limit: {ra} / {rb}"
    );
    assert_eq!(
        total_quantity(&pool, &did).await,
        297,
        "the deck never exceeds the cap"
    );
}

/// MVPs are mainboard-only, and import is the one writer that could break that:
/// it sets `board` on conflict, so importing a starred card onto another board
/// used to move the row and leave the star behind. A stranded star is invisible
/// to the podium cap, which counts mainboard stars only, so the deck could then
/// hold four. A CHECK constraint backs the fix; this proves the path.
#[sqlx::test]
async fn importing_a_starred_card_to_another_board_drops_the_star(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, did) = deck_for(&app, "starmover").await;
    seed_cards(
        &pool,
        &[card("Lightning Bolt").mono("R").type_line("Instant")],
    )
    .await;

    let (status, r) = app
        .post(
            &import_deck_cards_route(did.parse().unwrap()),
            json!({ "text": "1 Lightning Bolt" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "seed import: {r}");

    let sd_id: String = sqlx::query_scalar(
        "SELECT scryfall_data_id::text FROM deck_cards WHERE deck_id = $1::uuid",
    )
    .bind(&did)
    .fetch_one(&pool)
    .await
    .unwrap();
    let (status, r) = app
        .patch(
            &update_deck_card_route(did.parse().unwrap(), sd_id.parse().unwrap()),
            json!({ "mvp": true }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "star: {r}");
    // Guard against a vacuous pass: the star must really be set before the move.
    let starred: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM deck_cards WHERE deck_id = $1::uuid AND mvp_at IS NOT NULL AND board = 'deck'",
    )
    .bind(&did)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        starred, 1,
        "the card should be a mainboard MVP before the move"
    );

    // Re-import the same card onto the maybeboard. The row moves boards, and
    // the star must not travel with it.
    let (status, r) = app
        .post(
            &import_deck_cards_route(did.parse().unwrap()),
            json!({ "text": "1 Lightning Bolt", "board": "maybeboard" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "move import: {r}");

    let stranded: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM deck_cards WHERE deck_id = $1::uuid AND mvp_at IS NOT NULL AND board <> 'deck'",
    )
    .bind(&did)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(stranded, 0, "a star must not survive leaving the mainboard");
}

#[sqlx::test]
async fn an_import_past_the_line_limit_is_refused_and_writes_nothing(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, did) = deck_for(&app, "linelimit").await;
    seed_cards(&pool, &[card("Island").type_line("Basic Land — Island")]).await;

    let text = "1 Island\n".repeat(1_001);
    let (status, r) = app
        .post(
            &import_deck_cards_route(did.parse().unwrap()),
            json!({ "text": text }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "line limit: {r}");
    assert_eq!(total_quantity(&pool, &did).await, 0);
}

#[sqlx::test]
async fn an_import_body_past_the_size_limit_is_refused(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, did) = deck_for(&app, "bodylimit").await;

    // Fewer than 1,000 lines, so only the body size can refuse it.
    let text = format!("1 {}\n", "x".repeat(100)).repeat(700);
    let (status, _) = app
        .post(
            &import_deck_cards_route(did.parse().unwrap()),
            json!({ "text": text }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
}

/// Posts an import of `text` and returns its status.
async fn import(app: &TestApp, token: &str, deck_id: &str, text: &str, mode: &str) -> StatusCode {
    let (status, _) = app
        .post(
            &import_deck_cards_route(deck_id.parse().unwrap()),
            json!({ "text": text, "mode": mode }),
            Some(token),
        )
        .await;
    status
}

/// Seeds `count` lands named `name 0` and up.
async fn seed_lands(pool: &sqlx::PgPool, name: &str, count: usize) {
    let fixtures: Vec<_> = (0..count)
        .map(|n| card(&format!("{name} {n}")).type_line("Land"))
        .collect();
    seed_cards(pool, &fixtures).await;
}

#[sqlx::test]
async fn a_full_deck_takes_its_own_other_boards_again(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, did) = deck_for(&app, "fullboards").await;
    seed_lands(&pool, "Main", 5).await;
    seed_lands(&pool, "Spare", 2).await;

    // 495 on the mainboard and 5 across the other two: exactly the cap of 500.
    let others = "// Sideboard\n3 Spare 0\n// Maybeboard\n2 Spare 1";
    let full = format!("{}\n{others}", lines("Main", 5));
    let status = import(&app, &token, &did, &full, "add").await;
    assert_eq!(status, StatusCode::OK, "filling the deck");
    assert_eq!(total_quantity(&pool, &did).await, 500);

    let status = import(&app, &token, &did, others, "add").await;
    assert_eq!(status, StatusCode::OK, "the same cards add no copies");
    assert_eq!(total_quantity(&pool, &did).await, 500);

    let one_more = "// Sideboard\n4 Spare 0";
    let status = import(&app, &token, &did, one_more, "add").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "501 cards");
    assert_eq!(total_quantity(&pool, &did).await, 500);
}

#[sqlx::test]
async fn replace_counts_the_boards_it_leaves_alone(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, did) = deck_for(&app, "otherboards").await;
    seed_lands(&pool, "Side", 2).await;
    seed_lands(&pool, "Main", 4).await;

    let side = format!("// Sideboard\n{}", lines("Side", 2));
    let status = import(&app, &token, &did, &side, "add").await;
    assert_eq!(status, StatusCode::OK, "198 on the sideboard");

    let status = import(&app, &token, &did, &lines("Main", 4), "replace").await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "396 on the mainboard beside 198 on the sideboard"
    );
    assert_eq!(total_quantity(&pool, &did).await, 198, "nothing written");

    let status = import(&app, &token, &did, &lines("Main", 3), "replace").await;
    assert_eq!(status, StatusCode::OK, "297 beside 198");
    assert_eq!(total_quantity(&pool, &did).await, 495);
}

#[sqlx::test]
async fn replace_counts_a_card_that_changes_boards_once(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, did) = deck_for(&app, "boardmover").await;
    seed_lands(&pool, "Main", 5).await;
    seed_lands(&pool, "Extra", 1).await;
    let status = import(&app, &token, &did, &lines("Main", 5), "add").await;
    assert_eq!(status, StatusCode::OK, "495 on the mainboard");

    // Only the sideboard is named, so the mainboard keeps its other 396.
    let over = "// Sideboard\n99 Main 0\n6 Extra 0";
    let status = import(&app, &token, &did, over, "replace").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "501 cards");
    assert_eq!(total_quantity(&pool, &did).await, 495, "nothing written");

    let fits = "// Sideboard\n99 Main 0\n5 Extra 0";
    let status = import(&app, &token, &did, fits, "replace").await;
    assert_eq!(status, StatusCode::OK, "500 cards, the moved one once");
    assert_eq!(total_quantity(&pool, &did).await, 500);

    // Back to the mainboard: the moved card leaves the sideboard, Extra stays there.
    let status = import(&app, &token, &did, &lines("Main", 5), "replace").await;
    assert_eq!(status, StatusCode::OK, "495 beside Extra's 5");
    assert_eq!(total_quantity(&pool, &did).await, 500);
}
