//! Import honors a decklist's printing: `1 Card (SET) 123` lands that printing,
//! a line with no set lands the cheapest normal printing, a set the card lacks
//! falls back the same way, and no line ever resolves to an Art Series, token
//! or memorabilia printing.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    reason = "a test: helpers outside #[test] fns unwrap, and a panic is the failure report"
)]

mod common;

use axum::http::StatusCode;
use common::{TestApp, card, seed_cards};
use serde_json::json;
use uuid::Uuid;
use zwipe_core::http::paths::import_deck_cards_route;

/// Creates a verified user and a commander deck, returns `(token, deck_id)`.
async fn deck_for(app: &TestApp, username: &str) -> (String, Uuid) {
    let (token, _) = app.register_verified(username).await;
    let deck_id = app.create_deck(&token, "Printing Deck", "commander").await;
    (token, deck_id)
}

/// Imports `text` in add mode and asserts it succeeded.
async fn import(app: &TestApp, token: &str, deck_id: Uuid, text: &str) {
    let (status, body) = app
        .post(
            &import_deck_cards_route(deck_id),
            json!({ "text": text }),
            Some(token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "import {text:?}: {body}");
}

/// Every deck row as `(oracle_id, scryfall_data_id)`.
async fn deck_rows(pool: &sqlx::PgPool, deck_id: Uuid) -> Vec<(Uuid, Uuid)> {
    sqlx::query_as("SELECT oracle_id, scryfall_data_id FROM deck_cards WHERE deck_id = $1")
        .bind(deck_id)
        .fetch_all(pool)
        .await
        .unwrap()
}

/// The printing `latest_cards` picks for a card.
async fn default_printing(pool: &sqlx::PgPool, oracle_id: Uuid) -> Uuid {
    sqlx::query_scalar("SELECT id FROM latest_cards WHERE oracle_id = $1")
        .bind(oracle_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn a_named_printing_lands_that_printing(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, deck_id) = deck_for(&app, "printings").await;
    let oracle = Uuid::from_u128(0xde1);
    let isd = card("Delver of Secrets")
        .oracle(Some(oracle))
        .set("isd", "Innistrad")
        .collector_number("51");
    let inr = card("Delver of Secrets")
        .oracle(Some(oracle))
        .set("inr", "Innistrad Remastered")
        .collector_number("60");
    seed_cards(&pool, &[isd.clone(), inr.clone()]).await;

    import(&app, &token, deck_id, "1 Delver of Secrets (ISD) 51").await;
    assert_eq!(deck_rows(&pool, deck_id).await, vec![(oracle, isd.id())]);

    // A named printing moves the card the deck already holds.
    import(&app, &token, deck_id, "1 Delver of Secrets (INR) 60").await;
    assert_eq!(deck_rows(&pool, deck_id).await, vec![(oracle, inr.id())]);

    // The set alone, or a number the set lacks, takes that set's printing.
    import(&app, &token, deck_id, "1 Delver of Secrets (isd)").await;
    assert_eq!(deck_rows(&pool, deck_id).await, vec![(oracle, isd.id())]);
    import(&app, &token, deck_id, "1 Delver of Secrets (INR) 999").await;
    assert_eq!(deck_rows(&pool, deck_id).await, vec![(oracle, inr.id())]);

    // A bare name leaves the deck's printing alone.
    import(&app, &token, deck_id, "1 Delver of Secrets").await;
    assert_eq!(deck_rows(&pool, deck_id).await, vec![(oracle, inr.id())]);
}

#[sqlx::test]
async fn a_set_the_card_lacks_falls_back_to_the_default_printing(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, deck_id) = deck_for(&app, "fallback").await;
    let oracle = Uuid::from_u128(0xf00);
    seed_cards(
        &pool,
        &[
            card("Opt").oracle(Some(oracle)).set("xln", "Ixalan"),
            card("Opt").oracle(Some(oracle)).set("dom", "Dominaria"),
        ],
    )
    .await;

    import(&app, &token, deck_id, "4 Opt (M10) 51").await;
    let default = default_printing(&pool, oracle).await;
    assert_eq!(deck_rows(&pool, deck_id).await, vec![(oracle, default)]);
}

/// The Art Series card "Bloodline Keeper // Bloodline Keeper" has a front face
/// that matches the name `Bloodline Keeper`; the real card must win.
#[sqlx::test]
async fn no_line_resolves_to_an_art_series_token_or_memorabilia_printing(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, deck_id) = deck_for(&app, "artseries").await;
    let keeper = Uuid::from_u128(0xb1);
    let real = card("Bloodline Keeper // Lord of Lineage")
        .layout("transform")
        .oracle(Some(keeper))
        .set("isd", "Innistrad")
        .collector_number("90");
    // Sorts before the real card by name, so it would take the front-face key.
    let art_series = card("Bloodline Keeper // Bloodline Keeper")
        .layout("art_series")
        .set("isd", "Innistrad")
        .collector_number("90")
        .set_type("memorabilia");
    let gold_border = card("Bloodline Keeper // Lord of Lineage")
        .layout("transform")
        .oracle(Some(keeper))
        .set("wc11", "World Championship Decks 2011")
        .collector_number("90")
        .set_type("memorabilia");
    let token_card = card("Vampire").token().set("tisd", "Innistrad Tokens");
    seed_cards(&pool, &[real.clone(), art_series, gold_border, token_card]).await;

    import(&app, &token, deck_id, "1 Bloodline Keeper (ISD) 90").await;
    assert_eq!(deck_rows(&pool, deck_id).await, vec![(keeper, real.id())]);

    import(&app, &token, deck_id, "1 Bloodline Keeper (WC11) 90").await;
    assert_eq!(
        deck_rows(&pool, deck_id).await,
        vec![(keeper, real.id())],
        "a memorabilia printing is never named"
    );

    let (status, body) = app
        .post(
            &import_deck_cards_route(deck_id),
            json!({ "text": "1 Bloodline Keeper // Bloodline Keeper\n1 Vampire (TISD) 1" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let unresolved: Vec<&str> = body["unresolved"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        unresolved,
        vec!["Vampire"],
        "the token stays unresolved: {body}"
    );
    assert_eq!(
        deck_rows(&pool, deck_id).await,
        vec![(keeper, real.id())],
        "the Art Series name lands the playable card by its front face"
    );
}

#[sqlx::test]
async fn a_line_with_no_set_lands_the_cheapest_normal_printing(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, deck_id) = deck_for(&app, "cheapest").await;
    let bolt = Uuid::from_u128(0xb017);
    let cheap = card("Lightning Bolt")
        .oracle(Some(bolt))
        .set("m11", "Magic 2011")
        .usd("0.25");
    seed_cards(
        &pool,
        &[
            card("Lightning Bolt")
                .oracle(Some(bolt))
                .set("lea", "Limited Edition Alpha")
                .usd("28.99"),
            cheap.clone(),
            card("Lightning Bolt")
                .oracle(Some(bolt))
                .set("pmei", "Media Inserts")
                .promo(true)
                .usd("0.10"),
            card("Lightning Bolt")
                .oracle(Some(bolt))
                .set("2xm", "Double Masters")
                .finishes(&["foil"])
                .usd("0.05"),
            card("Lightning Bolt")
                .oracle(Some(bolt))
                .set("sld", "Secret Lair Drop")
                .lang("ja")
                .usd("0.01"),
        ],
    )
    .await;

    import(&app, &token, deck_id, "4 Lightning Bolt").await;
    assert_eq!(
        deck_rows(&pool, deck_id).await,
        vec![(bolt, cheap.id())],
        "not the promo, the foil-only or the Japanese printing"
    );

    // A set the card lacks falls back to the cheapest too.
    import(&app, &token, deck_id, "4 Lightning Bolt (M10) 1").await;
    assert_eq!(deck_rows(&pool, deck_id).await, vec![(bolt, cheap.id())]);
}

#[sqlx::test]
async fn a_usd_price_under_a_tenth_of_eur_never_lands(pool: sqlx::PgPool) {
    // Summer Magic Lightning Bolt: Scryfall reads $0.10 next to €5017.02.
    let app = TestApp::new(pool.clone());
    let (token, deck_id) = deck_for(&app, "summer").await;
    let bolt = Uuid::from_u128(0xb018);
    let foundations = card("Lightning Bolt")
        .oracle(Some(bolt))
        .set("fdc", "Foundations Commander")
        .usd("0.82")
        .eur("1.67");
    let usd_only = card("Lightning Bolt")
        .oracle(Some(bolt))
        .set("m11", "Magic 2011")
        .usd("0.90");
    seed_cards(
        &pool,
        &[
            card("Lightning Bolt")
                .oracle(Some(bolt))
                .set("sum", "Summer Magic / Edgar")
                .usd("0.10")
                .eur("5017.02"),
            foundations.clone(),
            usd_only,
        ],
    )
    .await;

    import(&app, &token, deck_id, "4 Lightning Bolt").await;
    assert_eq!(
        deck_rows(&pool, deck_id).await,
        vec![(bolt, foundations.id())],
        "the bad USD figure is skipped, the next cheapest lands"
    );
}

#[sqlx::test]
async fn a_printing_with_only_a_usd_price_still_lands_when_cheapest(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, deck_id) = deck_for(&app, "usdonly").await;
    let bolt = Uuid::from_u128(0xb019);
    let usd_only = card("Lightning Bolt")
        .oracle(Some(bolt))
        .set("m11", "Magic 2011")
        .usd("0.10");
    seed_cards(
        &pool,
        &[
            usd_only.clone(),
            card("Lightning Bolt")
                .oracle(Some(bolt))
                .set("fdc", "Foundations Commander")
                .usd("0.82")
                .eur("1.67"),
        ],
    )
    .await;

    import(&app, &token, deck_id, "4 Lightning Bolt").await;
    assert_eq!(deck_rows(&pool, deck_id).await, vec![(bolt, usd_only.id())]);
}

#[sqlx::test]
async fn a_card_with_no_priced_printing_lands_the_default_printing(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, deck_id) = deck_for(&app, "unpriced").await;
    let oracle = Uuid::from_u128(0x0b7);
    seed_cards(
        &pool,
        &[
            card("Opt").oracle(Some(oracle)).set("xln", "Ixalan"),
            card("Opt").oracle(Some(oracle)).set("dom", "Dominaria"),
        ],
    )
    .await;

    import(&app, &token, deck_id, "4 Opt").await;
    let default = default_printing(&pool, oracle).await;
    assert_eq!(deck_rows(&pool, deck_id).await, vec![(oracle, default)]);
}

/// Imports `text` and returns the names the import couldn't resolve.
async fn unresolved(app: &TestApp, token: &str, deck_id: Uuid, text: &str) -> Vec<String> {
    let (status, body) = app
        .post(
            &import_deck_cards_route(deck_id),
            json!({ "text": text }),
            Some(token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "import {text:?}: {body}");
    let cards = body.get("unresolved").and_then(|cards| cards.as_array());
    cards
        .unwrap()
        .iter()
        .map(|card| card.get("name").unwrap().as_str().unwrap().to_string())
        .collect()
}

#[sqlx::test]
async fn a_card_whose_newest_printing_is_memorabilia_lands_a_real_one(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, deck_id) = deck_for(&app, "cradle").await;
    let oracle = Uuid::from_u128(0x9ae);
    let real = card("Gaea's Cradle")
        .oracle(Some(oracle))
        .set("usg", "Urza's Saga")
        .collector_number("321");
    let gold_border = card("Gaea's Cradle")
        .oracle(Some(oracle))
        .set("wc99", "World Championship Decks 1999")
        .collector_number("ml321")
        .set_type("memorabilia");
    seed_cards(&pool, &[real.clone(), gold_border.clone()]).await;
    // `latest_cards` prefers the newest printing.
    sqlx::query("UPDATE scryfall_data SET released_at = '1998-10-12' WHERE id = $1")
        .bind(real.id())
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("REFRESH MATERIALIZED VIEW latest_cards")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        default_printing(&pool, oracle).await,
        gold_border.id(),
        "latest_cards picks the memorabilia printing"
    );

    for line in [
        "1 Gaea's Cradle",
        "1 Gaea's Cradle (USG) 321",
        "1 Gaea's Cradle (WC99) ml321",
    ] {
        sqlx::query("DELETE FROM deck_cards WHERE deck_id = $1")
            .bind(deck_id)
            .execute(&pool)
            .await
            .unwrap();
        assert_eq!(
            unresolved(&app, &token, deck_id, line).await,
            Vec::<String>::new(),
            "{line:?} resolves"
        );
        assert_eq!(
            deck_rows(&pool, deck_id).await,
            vec![(oracle, real.id())],
            "{line:?} lands the real printing"
        );
    }
}

#[sqlx::test]
async fn a_card_with_only_memorabilia_printings_stays_unresolved(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, deck_id) = deck_for(&app, "memorabilia").await;
    let gold_border = card("Heroes of the Realm")
        .set("htr", "Heroes of the Realm")
        .collector_number("1")
        .set_type("memorabilia");
    seed_cards(&pool, &[gold_border]).await;

    for line in ["1 Heroes of the Realm", "1 Heroes of the Realm (HTR) 1"] {
        assert_eq!(
            unresolved(&app, &token, deck_id, line).await,
            vec!["Heroes of the Realm"],
            "{line:?} has no printing to land"
        );
    }
    assert_eq!(deck_rows(&pool, deck_id).await, vec![]);
}
