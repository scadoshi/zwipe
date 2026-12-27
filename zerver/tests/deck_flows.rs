//! Deck lifecycle through the real router: profile CRUD, the unverified-email
//! deck cap, duplicate-name rejection, cross-user isolation (IDOR), and clone.
//!
//! Card-level tests (add/remove, card-copy on clone, suppressions) need real
//! `cards` rows and live in the card-serving slice with the fixture builder.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a test: helpers outside #[test] fns unwrap and index, and a panic is the failure report"
)]

use zwipe_core::http::paths::{DECK_ROUTE, clone_deck_route, deck_profile_route, deck_route};
mod common;

use axum::http::StatusCode;
use common::{TestApp, card, seed_cards, wait_for_lock_waiters};
use serde_json::json;
use zwipe_core::http::contracts::deck::HttpUpdateDeckProfile;
use zwipe_core::http::helpers::Patch;

#[sqlx::test]
async fn deck_profile_lifecycle(pool: sqlx::PgPool) {
    let app = TestApp::new(pool);
    let (token, _uid) = app.register("alice").await;

    // create
    let (status, deck) = app
        .post(
            DECK_ROUTE,
            json!({ "name": "My First Deck", "format": "commander" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "create: {deck}");
    let id = deck["id"].as_str().unwrap().to_string();
    assert_eq!(deck["name"], "My First Deck");

    // get profile + full deck
    let (status, prof) = app
        .get(&deck_profile_route(id.parse().unwrap()), Some(&token))
        .await;
    assert_eq!(status, StatusCode::OK, "get profile: {prof}");
    assert_eq!(prof["name"], "My First Deck");
    let (status, _full) = app
        .get(&deck_route(id.parse().unwrap()), Some(&token))
        .await;
    assert_eq!(status, StatusCode::OK);

    // list contains it
    let (status, list) = app.get(DECK_ROUTE, Some(&token)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        list.as_array()
            .unwrap()
            .iter()
            .any(|d| d["id"] == deck["id"]),
        "deck list missing the created deck: {list}"
    );

    // update the name (clean Patch wire: absent = unchanged).
    let (status, updated) = app
        .patch(
            &deck_route(id.parse().unwrap()),
            json!({ "name": "Renamed" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "update: {updated}");

    // A deck always has a name: explicit null is a 422, not a silent no-op.
    let (status, body) = app
        .patch(
            &deck_route(id.parse().unwrap()),
            json!({ "name": null }),
            Some(&token),
        )
        .await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "null name: {body}"
    );

    // PUT retired with the version gate.
    let (status, _) = app
        .put(
            &deck_route(id.parse().unwrap()),
            json!({ "name": "Renamed Again" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED, "PUT must be gone");
    let (_, prof) = app
        .get(&deck_profile_route(id.parse().unwrap()), Some(&token))
        .await;
    assert_eq!(prof["name"], "Renamed");

    // delete => 204, then gone
    let (status, _) = app
        .delete(&deck_route(id.parse().unwrap()), Some(&token))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "delete");
    let (status, _) = app
        .get(&deck_profile_route(id.parse().unwrap()), Some(&token))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "profile after delete");
}

#[sqlx::test]
async fn unverified_deck_cap_then_verify_unlocks(pool: sqlx::PgPool) {
    let app = TestApp::new(pool);
    let (token, uid) = app.register("bob").await;

    // unverified cap = 1 deck
    let (s1, _) = app
        .post(DECK_ROUTE, json!({ "name": "Deck 1" }), Some(&token))
        .await;
    assert_eq!(s1, StatusCode::CREATED);
    let (s2, e) = app
        .post(DECK_ROUTE, json!({ "name": "Deck 2" }), Some(&token))
        .await;
    assert_eq!(
        s2,
        StatusCode::UNPROCESSABLE_ENTITY,
        "unverified 2nd deck should be capped: {e}"
    );

    // verifying lifts the cap
    app.verify_email(&uid).await;
    let (s3, _) = app
        .post(DECK_ROUTE, json!({ "name": "Deck 2" }), Some(&token))
        .await;
    assert_eq!(s3, StatusCode::CREATED, "verified 2nd deck should succeed");
}

#[sqlx::test]
async fn duplicate_deck_name_rejected(pool: sqlx::PgPool) {
    let app = TestApp::new(pool);
    // Verified, so the cap lifts and the second create reaches the duplicate check.
    let (token, _) = app.register_verified("carol").await;

    let (s1, _) = app
        .post(DECK_ROUTE, json!({ "name": "Twin" }), Some(&token))
        .await;
    assert_eq!(s1, StatusCode::CREATED);
    let (s2, _) = app
        .post(DECK_ROUTE, json!({ "name": "Twin" }), Some(&token))
        .await;
    assert_eq!(
        s2,
        StatusCode::CONFLICT,
        "duplicate name should be rejected"
    );
}

#[sqlx::test]
async fn cannot_touch_another_users_deck(pool: sqlx::PgPool) {
    let app = TestApp::new(pool);
    let (a_token, _) = app.register("dave").await;
    let (_, deck) = app
        .post(DECK_ROUTE, json!({ "name": "Private" }), Some(&a_token))
        .await;
    let id = deck["id"].as_str().unwrap().to_string();

    // 404 (not 403): another user's deck must look nonexistent, no existence leak.
    let (b_token, _) = app.register("erin").await;
    let (status, _) = app
        .get(&deck_route(id.parse().unwrap()), Some(&b_token))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "B reading A's deck must 404");
    let (status, _) = app
        .delete(&deck_route(id.parse().unwrap()), Some(&b_token))
        .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "B deleting A's deck must 404"
    );
    // A's deck still there
    let (status, _) = app
        .get(&deck_route(id.parse().unwrap()), Some(&a_token))
        .await;
    assert_eq!(status, StatusCode::OK, "A's deck should be untouched");
}

#[sqlx::test]
async fn clone_creates_a_new_deck(pool: sqlx::PgPool) {
    let app = TestApp::new(pool);
    let (token, _) = app.register_verified("frank").await;

    let id = app
        .create_deck(&token, "Original", "commander")
        .await
        .to_string();

    let (status, cloned) = app
        .post(
            &clone_deck_route(id.parse().unwrap()),
            json!({ "new_name": "Original Copy" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "clone: {cloned}");
    let clone_id = cloned["deck_id"].as_str().unwrap();
    assert_ne!(clone_id, id, "clone must get a new id");

    // now two decks exist, and the clone carries the new name
    let (_, list) = app.get(DECK_ROUTE, Some(&token)).await;
    assert_eq!(list.as_array().unwrap().len(), 2);
    let (_, clone_prof) = app
        .get(&deck_profile_route(clone_id.parse().unwrap()), Some(&token))
        .await;
    assert_eq!(clone_prof["name"], "Original Copy");
}

/// Deck-level oracle tags round-trip the wire: create dedupes + persists them,
/// get reads them back, update replaces the set, and `[]` clears them.
#[sqlx::test]
async fn deck_oracle_tags_round_trip(pool: sqlx::PgPool) {
    let app = TestApp::new(pool);
    let (token, _uid) = app.register("otagger").await;

    // create with a duplicate slug -> deduped on the way in
    let (status, deck) = app
        .post(
            DECK_ROUTE,
            json!({ "name": "Otag Deck", "oracle_tags": ["spot-removal", "ramp", "spot-removal"] }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "create: {deck}");
    assert_eq!(deck["oracle_tags"], json!(["spot-removal", "ramp"]));
    let id = deck["id"].as_str().unwrap().to_string();

    // get profile reads them back
    let (status, prof) = app
        .get(&deck_profile_route(id.parse().unwrap()), Some(&token))
        .await;
    assert_eq!(status, StatusCode::OK, "get: {prof}");
    assert_eq!(prof["oracle_tags"], json!(["spot-removal", "ramp"]));

    // update replaces the full set (body built via the contract builder, so all
    // the update's required fields are present, like the real client sends)
    let update_body = serde_json::to_value(
        HttpUpdateDeckProfile::builder()
            .oracle_tags(Patch::Set(Some(vec!["lifegain".to_string()])))
            .build(),
    )
    .unwrap();
    let (status, upd) = app
        .patch(&deck_route(id.parse().unwrap()), update_body, Some(&token))
        .await;
    assert_eq!(status, StatusCode::OK, "update: {upd}");
    assert_eq!(upd["oracle_tags"], json!(["lifegain"]));

    // Set to an empty vec clears them
    let clear_body = serde_json::to_value(
        HttpUpdateDeckProfile::builder()
            .oracle_tags(Patch::Set(Some(vec![])))
            .build(),
    )
    .unwrap();
    let (status, cleared) = app
        .patch(&deck_route(id.parse().unwrap()), clear_body, Some(&token))
        .await;
    assert_eq!(status, StatusCode::OK, "clear: {cleared}");
    assert_eq!(cleared["oracle_tags"], json!([]));
}

/// Locks the decks table against inserts, then lets go once two requests are
/// queued behind a lock, so requests fired together race for the last slot.
async fn hold_deck_inserts(pool: &sqlx::PgPool) -> impl Future<Output = ()> {
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("LOCK TABLE decks IN SHARE ROW EXCLUSIVE MODE")
        .execute(&mut *tx)
        .await
        .unwrap();
    async move {
        wait_for_lock_waiters(pool, 2).await;
        tx.commit().await.unwrap();
    }
}

/// Registers a verified user with 19 decks, one below the cap, and returns
/// `(token, user_id, source_deck_id)`.
async fn user_one_below_the_cap(app: &TestApp, username: &str) -> (String, String, uuid::Uuid) {
    let (token, uid) = app.register_verified(username).await;
    let (status, deck) = app
        .post(DECK_ROUTE, json!({ "name": "Source" }), Some(&token))
        .await;
    assert_eq!(status, StatusCode::CREATED, "create: {deck}");
    let source = deck["id"].as_str().unwrap().parse().unwrap();
    sqlx::query(
        "INSERT INTO decks (name, user_id) SELECT 'Filler ' || n, $1::uuid FROM generate_series(1, 18) AS n",
    )
    .bind(&uid)
    .execute(&app.pool)
    .await
    .unwrap();
    (token, uid, source)
}

async fn deck_count(pool: &sqlx::PgPool, uid: &str) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM decks WHERE user_id = $1::uuid")
        .bind(uid)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Two creates racing at the cap leave the user exactly at it: the count and
/// the insert share one transaction under a lock on the user row.
#[sqlx::test]
async fn concurrent_creates_stop_at_the_deck_cap(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, uid, _) = user_one_below_the_cap(&app, "racer").await;

    let hold = hold_deck_inserts(&pool).await;
    let ((first, _), (second, _), ()) = tokio::join!(
        app.post(DECK_ROUTE, json!({ "name": "Race A" }), Some(&token)),
        app.post(DECK_ROUTE, json!({ "name": "Race B" }), Some(&token)),
        hold,
    );
    assert_eq!(
        deck_count(&pool, &uid).await,
        20,
        "statuses {first} and {second}"
    );
}

/// Two clones racing at the cap leave the user exactly at it.
#[sqlx::test]
async fn concurrent_clones_stop_at_the_deck_cap(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, uid, source) = user_one_below_the_cap(&app, "cloneracer").await;

    let route = clone_deck_route(source);
    let hold = hold_deck_inserts(&pool).await;
    let ((first, _), (second, _), ()) = tokio::join!(
        app.post(&route, json!({ "new_name": "Copy A" }), Some(&token)),
        app.post(&route, json!({ "new_name": "Copy B" }), Some(&token)),
        hold,
    );
    assert_eq!(
        deck_count(&pool, &uid).await,
        20,
        "statuses {first} and {second}"
    );
}

#[sqlx::test]
async fn a_mismatched_partner_pair_saves_with_a_warning(pool: sqlx::PgPool) {
    let tymna = card("Tymna the Weaver")
        .type_line("Legendary Creature \u{2014} Human Cleric")
        .keywords(&["Lifelink", "Partner"])
        .oracle_text("Lifelink\nPartner (You can have two commanders if both have partner.)");
    let wernog = card("Wernog, Rider's Chaplain")
        .type_line("Legendary Creature \u{2014} Human Cleric")
        .keywords(&["Investigate", "Partner"])
        .oracle_text(
            "Investigate.\nPartner\u{2014}Friends forever (You can have two commanders if both have this ability.)",
        );
    let (tymna_id, wernog_id) = (tymna.id(), wernog.id());
    seed_cards(&pool, &[tymna, wernog]).await;
    let app = TestApp::new(pool);
    let (token, _uid) = app.register("tymna").await;

    let (status, deck) = app
        .post(
            DECK_ROUTE,
            json!({
                "name": "Weaver and Chaplain",
                "format": "commander",
                "commander_id": tymna_id,
                "partner_commander_id": wernog_id,
            }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "create: {deck}");

    let id = deck["id"].as_str().unwrap().parse().unwrap();
    let (status, full) = app.get(&deck_route(id), Some(&token)).await;
    assert_eq!(status, StatusCode::OK, "get: {full}");
    let warnings = full["warnings"].as_array().unwrap();
    assert!(
        warnings.iter().any(|w| w["message"]
            .as_str()
            .is_some_and(|m| m.contains("cannot be partners"))
            && w["scryfall_data_id"] == json!(wernog_id)),
        "no partner warning: {warnings:?}"
    );
}

#[sqlx::test]
async fn a_deck_whose_commander_cannot_be_read_fails_to_open(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, _) = app.register_verified("unread").await;
    let commander = card("Unread Captain")
        .type_line("Legendary Creature")
        .commander_legal();
    let commander_id = commander.id();
    seed_cards(&pool, &[commander]).await;
    let deck_id = app.create_deck(&token, "Unread", "commander").await;
    let route = deck_route(deck_id);

    let (status, deck) = app.get(&route, Some(&token)).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "a deck with no commander opens: {deck}"
    );

    let (status, body) = app
        .patch(
            &route,
            json!({ "commander_id": commander_id.to_string() }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "set the commander: {body}");
    let (status, deck) = app.get(&route, Some(&token)).await;
    assert_eq!(status, StatusCode::OK, "{deck}");
    assert_eq!(
        deck["command_zone_cards"][0]["scryfall_data"]["name"],
        "Unread Captain"
    );

    // Only the commander's own row fails to read; the deck's other reads still work.
    sqlx::query("UPDATE scryfall_data SET legalities = '1'::jsonb WHERE id = $1")
        .bind(commander_id)
        .execute(&pool)
        .await
        .unwrap();
    let (status, deck) = app.get(&route, Some(&token)).await;
    assert_eq!(
        status,
        StatusCode::INTERNAL_SERVER_ERROR,
        "a failed read is an error, not a deck without its commander: {deck}"
    );
}
