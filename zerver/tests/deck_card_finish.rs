//! A deck card's finish: an add stores the one asked for where the printing is sold in it and
//! the printing's default otherwise (a finish the printing isn't sold in included), a patch sets it
//! alone or with a printing, a new printing keeps the finish where it is sold in it, an import
//! keeps a line's `*F*` or `*E*` where it can, a clone copies every finish, and the deck list's
//! total prices each copy in its finish.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    reason = "a test: helpers outside #[test] fns unwrap, and a panic is the failure report"
)]

mod common;

use axum::http::StatusCode;
use common::{CardFixture, TestApp, card, seed_cards};
use serde_json::{Value, json};
use uuid::Uuid;
use zwipe_core::http::paths::{
    DECK_ROUTE, clone_deck_route, create_deck_card_route, delete_deck_card_route,
    import_deck_cards_route, update_deck_card_route,
};

/// A verified user's commander deck holding nothing, and its token.
async fn deck_for(app: &TestApp, username: &str) -> (String, Uuid) {
    let (token, _) = app.register_verified(username).await;
    let deck_id = app.create_deck(&token, "Shiny", "commander").await;
    (token, deck_id)
}

/// Two printings of one card: one sold nonfoil and foil, one sold etched alone.
fn two_printings() -> (CardFixture, CardFixture) {
    let oracle = Some(Uuid::from_u128(0xf011));
    let both = card("Sol Ring")
        .oracle(oracle)
        .set("cmm", "Commander Masters")
        .finishes(&["nonfoil", "foil"]);
    let etched = card("Sol Ring")
        .oracle(oracle)
        .set("cmr", "Commander Legends")
        .finishes(&["etched"]);
    (both, etched)
}

/// Adds one copy of `printing`, asking for `finish` where it is given.
async fn add(
    app: &TestApp,
    token: &str,
    deck_id: Uuid,
    printing: &CardFixture,
    finish: Option<&str>,
) -> (StatusCode, Value) {
    let body = json!({
        "scryfall_data_id": printing.id().to_string(),
        "oracle_id": printing.oracle_id().unwrap().to_string(),
        "quantity": 1,
        "finish": finish,
    });
    app.post(&create_deck_card_route(deck_id), body, Some(token))
        .await
}

/// The finish stored on the deck's one row.
async fn stored_finish(pool: &sqlx::PgPool, deck_id: Uuid) -> String {
    sqlx::query_scalar("SELECT finish FROM deck_cards WHERE deck_id = $1")
        .bind(deck_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn an_add_stores_the_finish_asked_for_or_the_default(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (both, etched) = two_printings();
    seed_cards(&pool, &[both.clone(), etched.clone()]).await;

    let (token, deck_id) = deck_for(&app, "foiladd").await;
    let (status, body) = add(&app, &token, deck_id, &both, Some("foil")).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["finish"], "foil");
    assert_eq!(stored_finish(&pool, deck_id).await, "foil");

    // Asking for none stores the printing's default: etched, for one sold in nothing else.
    let (token, deck_id) = deck_for(&app, "etchadd").await;
    let (status, body) = add(&app, &token, deck_id, &etched, None).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(stored_finish(&pool, deck_id).await, "etched");
}

#[sqlx::test]
async fn a_finish_the_printing_is_not_sold_in_lands_its_default(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (both, etched) = two_printings();
    seed_cards(&pool, &[both.clone(), etched.clone()]).await;
    let (token, deck_id) = deck_for(&app, "unsold").await;

    let (status, body) = add(&app, &token, deck_id, &both, Some("etched")).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["finish"], "nonfoil");

    let (status, body) = app
        .patch(
            &update_deck_card_route(deck_id, both.id()),
            json!({ "finish": "etched" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(stored_finish(&pool, deck_id).await, "nonfoil");

    // A printing swap asking for a finish the new printing isn't sold in.
    let (status, body) = app
        .patch(
            &update_deck_card_route(deck_id, both.id()),
            json!({ "scryfall_data_id": etched.id().to_string(), "finish": "foil" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(stored_finish(&pool, deck_id).await, "etched");
}

#[sqlx::test]
async fn an_old_app_undo_re_adds_a_foil_only_row_it_removed(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let foil_only = card("Mox Amber").finishes(&["foil"]);
    seed_cards(&pool, std::slice::from_ref(&foil_only)).await;
    let (token, deck_id) = deck_for(&app, "oldundo").await;
    add(&app, &token, deck_id, &foil_only, None).await;
    // A row from before finishes were stored holds the column's nonfoil default.
    sqlx::query("UPDATE deck_cards SET finish = 'nonfoil' WHERE deck_id = $1")
        .bind(deck_id)
        .execute(&pool)
        .await
        .unwrap();
    let (status, _) = app
        .delete(
            &delete_deck_card_route(deck_id, foil_only.id()),
            Some(&token),
        )
        .await;
    assert!(status.is_success(), "{status}");

    // Undo sends the stored finish back as it was.
    let (status, body) = add(&app, &token, deck_id, &foil_only, Some("nonfoil")).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(stored_finish(&pool, deck_id).await, "foil");
}

#[sqlx::test]
async fn a_patch_sets_the_finish_and_a_new_printing_keeps_it_where_it_can(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (both, etched) = two_printings();
    seed_cards(&pool, &[both.clone(), etched.clone()]).await;
    let (token, deck_id) = deck_for(&app, "patchfin").await;
    add(&app, &token, deck_id, &both, None).await;

    // The finish alone.
    let (status, body) = app
        .patch(
            &update_deck_card_route(deck_id, both.id()),
            json!({ "finish": "foil" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(stored_finish(&pool, deck_id).await, "foil");

    // A printing not sold in foil takes its default.
    let (status, body) = app
        .patch(
            &update_deck_card_route(deck_id, both.id()),
            json!({ "scryfall_data_id": etched.id().to_string() }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(stored_finish(&pool, deck_id).await, "etched");

    // A printing and its finish together.
    let (status, body) = app
        .patch(
            &update_deck_card_route(deck_id, etched.id()),
            json!({ "scryfall_data_id": both.id().to_string(), "finish": "foil" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["finish"], "foil");
    assert_eq!(stored_finish(&pool, deck_id).await, "foil");

    // An explicit null is refused, as for every field of the patch.
    let (status, _) = app
        .patch(
            &update_deck_card_route(deck_id, both.id()),
            json!({ "finish": null }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

/// Imports `text` into the deck, asserting it went through.
async fn import(app: &TestApp, token: &str, deck_id: Uuid, text: &str) {
    let (status, body) = app
        .post(
            &import_deck_cards_route(deck_id),
            json!({ "text": text }),
            Some(token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{text}: {body}");
}

#[sqlx::test]
async fn an_import_keeps_a_marked_finish_where_the_printing_is_sold_in_it(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (both, etched) = two_printings();
    seed_cards(&pool, &[both.clone(), etched.clone()]).await;
    let (token, deck_id) = deck_for(&app, "importfin").await;
    let import = |text| import(&app, &token, deck_id, text);

    import("1 Sol Ring (CMM) *F*").await;
    assert_eq!(stored_finish(&pool, deck_id).await, "foil");

    // A bare line keeps the copy the deck has.
    import("1 Sol Ring").await;
    assert_eq!(stored_finish(&pool, deck_id).await, "foil");

    // A marker the printing isn't sold in lands its default, never failing the import.
    import("1 Sol Ring (CMR) *F*").await;
    assert_eq!(stored_finish(&pool, deck_id).await, "etched");
}

#[sqlx::test]
async fn an_unnamed_mark_is_checked_against_the_printing_the_deck_keeps(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (both, etched) = two_printings();
    seed_cards(&pool, &[both.clone(), etched.clone()]).await;

    // A line whose printing isn't found keeps the deck's own printing, so the mark must be one
    // that printing is sold in or the copy stays as it is.
    let (token, deck_id) = deck_for(&app, "keptetch").await;
    add(&app, &token, deck_id, &etched, None).await;
    import(&app, &token, deck_id, "1 Sol Ring (ZZZ) *F*").await;
    assert_eq!(stored_finish(&pool, deck_id).await, "etched");

    let (token, deck_id) = deck_for(&app, "keptboth").await;
    add(&app, &token, deck_id, &both, None).await;
    import(&app, &token, deck_id, "1 Sol Ring (ZZZ) *E*").await;
    assert_eq!(stored_finish(&pool, deck_id).await, "nonfoil");
    import(&app, &token, deck_id, "1 Sol Ring *F*").await;
    assert_eq!(stored_finish(&pool, deck_id).await, "foil");
}

#[sqlx::test]
async fn a_clone_copies_each_card_s_finish(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (both, etched) = two_printings();
    seed_cards(&pool, &[both.clone(), etched]).await;
    let (token, deck_id) = deck_for(&app, "clonefin").await;
    add(&app, &token, deck_id, &both, Some("foil")).await;

    let (status, cloned) = app
        .post(
            &clone_deck_route(deck_id),
            json!({ "new_name": "Shiny Copy" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "clone: {cloned}");
    let clone_id: Uuid = cloned["deck_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(stored_finish(&pool, clone_id).await, "foil");
}

#[sqlx::test]
async fn the_deck_list_total_prices_each_copy_in_its_finish(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (both, _) = two_printings();
    let both = both.usd("1.00").usd_finished(Some("5.00"), None);
    let etched = card("Etched Relic")
        .finishes(&["etched"])
        .usd_finished(None, Some("4.00"));
    let foil_only = card("Mox Amber")
        .finishes(&["foil"])
        .usd_finished(Some("3.00"), None);
    seed_cards(&pool, &[both.clone(), etched.clone(), foil_only.clone()]).await;
    let (token, deck_id) = deck_for(&app, "pricefin").await;
    add(&app, &token, deck_id, &both, Some("foil")).await;
    add(&app, &token, deck_id, &foil_only, None).await;
    // A stored nonfoil on a printing sold only in etched reads as its etched copy.
    let (status, body) = add(&app, &token, deck_id, &etched, None).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    sqlx::query("UPDATE deck_cards SET finish = 'nonfoil' WHERE scryfall_data_id = $1")
        .bind(etched.id())
        .execute(&pool)
        .await
        .unwrap();

    let (_, list) = app.get(DECK_ROUTE, Some(&token)).await;
    let total = list.as_array().unwrap()[0]["total_price_usd"]
        .as_f64()
        .unwrap();
    assert!(
        (total - 12.0).abs() < 1e-9,
        "5 foil + 3 foil + 4 etched: {total}"
    );
}

#[sqlx::test]
async fn the_finish_settle_migration_writes_each_row_s_shown_finish_once(pool: sqlx::PgPool) {
    use zwipe_core::domain::card::card_finish::CardFinish;

    let app = TestApp::new(pool.clone());
    // (printing's finishes, stored finish before the migration)
    let rows: [(&[&str], &str); 6] = [
        (&["foil"], "nonfoil"),
        (&["etched"], "nonfoil"),
        (&["foil", "etched"], "nonfoil"),
        (&["nonfoil", "foil"], "etched"),
        (&["nonfoil", "foil"], "foil"),
        (&[], "nonfoil"),
    ];
    let printings: Vec<CardFixture> = rows
        .iter()
        .enumerate()
        .map(|(at, (sold, _))| card(&format!("Relic {at}")).finishes(sold))
        .collect();
    seed_cards(&pool, &printings).await;
    let (token, deck_id) = deck_for(&app, "settlemig").await;
    for (printing, (_, stored)) in printings.iter().zip(rows) {
        add(&app, &token, deck_id, printing, None).await;
        sqlx::query("UPDATE deck_cards SET finish = $1 WHERE scryfall_data_id = $2")
            .bind(stored)
            .bind(printing.id())
            .execute(&pool)
            .await
            .unwrap();
    }

    let migration = include_str!("../migrations/20261206130000_deck_card_finish_settle.sql");
    let settled = sqlx::raw_sql(migration).execute(&pool).await.unwrap();
    assert_eq!(settled.rows_affected(), 4, "the four mismatched rows");
    let again = sqlx::raw_sql(migration).execute(&pool).await.unwrap();
    assert_eq!(again.rows_affected(), 0, "a rerun changes nothing");

    for (printing, (sold, stored)) in printings.iter().zip(rows) {
        let finishes: Vec<String> = sold.iter().map(|f| (*f).to_owned()).collect();
        let shown = CardFinish::settle(Some(stored.parse().unwrap()), &finishes);
        let now: String =
            sqlx::query_scalar("SELECT finish FROM deck_cards WHERE scryfall_data_id = $1")
                .bind(printing.id())
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(now, shown.as_str(), "{stored} on {sold:?}");
    }
}
