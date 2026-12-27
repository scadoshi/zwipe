//! The card role targets on a deck through the real router: saving, clearing and copying them, and
//! what they and today's swipes do to the deck's swipe pile.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a test: helpers outside #[test] fns unwrap and index, and a panic is the failure report"
)]

mod common;

use axum::http::{HeaderName, Method, StatusCode};
use chrono::{DateTime, NaiveTime, TimeDelta, Timelike, Utc};
use chrono_tz::Tz;
use common::{CardFixture, TestApp, card, seed_cards};
use serde_json::{Value, json};
use uuid::Uuid;
use zwipe::domain::deck::models::deck::role_lifts::{
    SWIPE_WINDOW, Shortfalls, SwipeOutcome, leans,
};
use zwipe::domain::deck::ports::DeckRepository;
use zwipe::outbound::sqlx::postgres::Postgres;
use zwipe_core::domain::deck::requests::get_deck_profile::GetDeckProfile;
use zwipe_core::http::endpoint::TIME_ZONE_HEADER;
use zwipe_core::http::paths::{
    DECK_ROUTE, clone_deck_route, create_deck_card_route, deck_profile_route, deck_route,
    delete_deck_card_route, search_deck_cards_route, share_deck_route, shared_deck_route,
    skip_deck_card_route, unskip_deck_card_route,
};

const TARGETS: [&str; 4] = [
    "ramp_target",
    "draw_target",
    "removal_target",
    "wipe_target",
];

/// The four targets of a deck reply, null where the reply leaves one out.
fn targets(deck: &Value) -> [Value; 4] {
    TARGETS.map(|field| deck.get(field).cloned().unwrap_or(Value::Null))
}

#[sqlx::test]
async fn targets_save_clear_and_survive_an_older_client(pool: sqlx::PgPool) {
    let app = TestApp::new(pool);
    let (token, _) = app.register_verified("targets").await;
    let (status, deck) = app
        .post(
            DECK_ROUTE,
            json!({
                "name": "Targets", "format": "commander",
                "ramp_target": 12, "draw_target": 9, "removal_target": 0, "wipe_target": 2,
            }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "create: {deck}");
    assert_eq!(targets(&deck), [json!(12), json!(9), json!(0), json!(2)]);
    let id: Uuid = deck["id"].as_str().unwrap().parse().unwrap();

    // An older client names only the fields it knows.
    let (status, deck) = app
        .patch(
            &deck_route(id),
            json!({ "name": "Renamed", "land_target": 36 }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "older client: {deck}");
    assert_eq!(
        targets(&deck),
        [json!(12), json!(9), json!(0), json!(2)],
        "a field left out is left alone"
    );

    // Null clears one, and a number sets one.
    let (status, _) = app
        .patch(
            &deck_route(id),
            json!({ "ramp_target": null, "wipe_target": 4 }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, deck) = app.get(&deck_profile_route(id), Some(&token)).await;
    assert_eq!(status, StatusCode::OK, "profile: {deck}");
    assert_eq!(targets(&deck), [Value::Null, json!(9), json!(0), json!(4)]);
    let (status, decks) = app.get(DECK_ROUTE, Some(&token)).await;
    assert_eq!(status, StatusCode::OK, "list: {decks}");
    assert_eq!(targets(&decks[0]), targets(&deck), "the list agrees");

    for bad in [-1, 101] {
        for field in TARGETS {
            let (status, body) = app
                .patch(&deck_route(id), json!({ field: bad }), Some(&token))
                .await;
            assert_eq!(
                status,
                StatusCode::UNPROCESSABLE_ENTITY,
                "{field} {bad}: {body}"
            );
        }
    }

    let (status, copy) = app
        .post(
            &clone_deck_route(id),
            json!({ "new_name": "Copy" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "copy: {copy}");
    let copy_id: Uuid = copy["deck_id"].as_str().unwrap().parse().unwrap();
    let (_, copy) = app.get(&deck_profile_route(copy_id), Some(&token)).await;
    assert_eq!(targets(&copy), targets(&deck), "a copy keeps the targets");
}

/// A Commander deck whose commander has synergy data naming only itself, so every other card is
/// unscored and the lifts alone order the pile. Returns the token and the deck.
async fn synergy_deck(
    app: &TestApp,
    pool: &sqlx::PgPool,
    commander: (Uuid, Uuid),
) -> (String, Uuid) {
    let (token, _) = app.register_verified("lifter").await;
    let payload = json!({
        "lists": [{ "tag": "hi", "cards": [{ "name": "Lift Commander", "synergy": 0.9 }] }]
    });
    sqlx::query(
        "INSERT INTO commander_synergy (oracle_id, commander_name, payload) VALUES ($1, 'Lift Commander', $2)",
    )
    .bind(commander.1)
    .bind(sqlx::types::Json(&payload))
    .execute(pool)
    .await
    .unwrap();
    let deck = app.create_deck(&token, "Lifts", "commander").await;
    let (status, body) = app
        .patch(
            &deck_route(deck),
            json!({ "commander_id": commander.0 }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "commander: {body}");
    (token, deck)
}

/// How many of the first page's names start with `prefix`, asked from `zone`.
async fn on_first_page(app: &TestApp, token: &str, deck: Uuid, zone: &str, prefix: &str) -> usize {
    let (status, _, body) = app
        .send_raw(
            Method::POST,
            &search_deck_cards_route(deck),
            Some(json!({})),
            Some(token),
            &[(HeaderName::from_static(TIME_ZONE_HEADER), zone.to_owned())],
        )
        .await;
    assert_eq!(status, StatusCode::OK, "serve: {body}");
    body["cards"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| {
            c["scryfall_data"]["name"]
                .as_str()
                .unwrap()
                .starts_with(prefix)
        })
        .count()
}

/// The commander every pile here belongs to.
fn lift_commander() -> CardFixture {
    card("Lift Commander")
        .type_line("Legendary Creature \u{2014} Human")
        .commander_legal()
}

/// A card's printing and oracle ids.
fn ids(fixture: &CardFixture) -> (Uuid, Uuid) {
    (fixture.id(), fixture.oracle_id().unwrap())
}

/// Puts 50 copies of a card in the deck, so a Commander deck is half full.
async fn half_fill(pool: &sqlx::PgPool, deck: Uuid, filler: (Uuid, Uuid)) {
    sqlx::query(
        "INSERT INTO deck_cards (deck_id, scryfall_data_id, oracle_id, quantity) VALUES ($1, $2, $3, 50)",
    )
    .bind(deck)
    .bind(filler.0)
    .bind(filler.1)
    .execute(pool)
    .await
    .unwrap();
}

/// A half full deck with no wipes serves wipes on its first page, and a target of 0 stops that.
/// Four wipes sort last by name behind 60 plain cards, so only the lift brings them forward. A page
/// holds 24 of its hand of 25 and leaves one for the deep pool, so one of the four may miss it.
#[sqlx::test]
async fn a_short_deck_serves_what_it_lacks_until_the_target_is_zero(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let commander = lift_commander();
    let commander_ids = ids(&commander);
    let filler = card("Held Forest").type_line("Basic Land");
    let filler_ids = ids(&filler);
    let mut fixtures = vec![commander, filler];
    fixtures.extend((1..=60).map(|i| card(&format!("Aaa{i:02}"))));
    fixtures.extend((1..=4).map(|i| card(&format!("Zzz{i:02}")).categories(&["wipe"])));
    seed_cards(&pool, &fixtures).await;
    let (token, deck) = synergy_deck(&app, &pool, commander_ids).await;

    assert_eq!(
        on_first_page(&app, &token, deck, "UTC", "Zzz").await,
        0,
        "an empty deck is short on nothing"
    );

    half_fill(&pool, deck, filler_ids).await;
    assert!(on_first_page(&app, &token, deck, "UTC", "Zzz").await >= 3);

    let (status, _) = app
        .patch(&deck_route(deck), json!({ "wipe_target": 0 }), Some(&token))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(on_first_page(&app, &token, deck, "UTC", "Zzz").await, 0);
}

/// A half full deck with no ramp and no wipes is as far behind on both by share, but by 5 ramp and
/// 2 wipes, so ramp fills the page. The wipes sort first by name, so equal pulls would put them
/// ahead, and the page's one deep pool card may be a wipe.
#[sqlx::test]
async fn a_big_gap_serves_before_a_small_one(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let commander = lift_commander();
    let commander_ids = ids(&commander);
    let filler = card("Held Forest").type_line("Basic Land");
    let filler_ids = ids(&filler);
    let mut fixtures = vec![commander, filler];
    fixtures.extend((1..=4).map(|i| card(&format!("Aaa{i:02}")).categories(&["wipe"])));
    fixtures.extend((1..=40).map(|i| card(&format!("Zzz{i:02}")).categories(&["ramp"])));
    seed_cards(&pool, &fixtures).await;
    let (token, deck) = synergy_deck(&app, &pool, commander_ids).await;
    half_fill(&pool, deck, filler_ids).await;

    assert!(on_first_page(&app, &token, deck, "UTC", "Aaa").await <= 1);
    assert!(on_first_page(&app, &token, deck, "UTC", "Zzz").await >= 24);
}

/// Lands carry no role, so their own count lifts them: a half full deck with none serves them on
/// its first page, until its land target is 0.
#[sqlx::test]
async fn a_deck_short_on_lands_serves_lands(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let commander = lift_commander();
    let commander_ids = ids(&commander);
    let filler = card("Held Creature");
    let filler_ids = ids(&filler);
    let mut fixtures = vec![commander, filler];
    fixtures.extend((1..=60).map(|i| card(&format!("Aaa{i:02}"))));
    fixtures.extend((1..=4).map(|i| card(&format!("Zzz{i:02}")).type_line("Land")));
    seed_cards(&pool, &fixtures).await;
    let (token, deck) = synergy_deck(&app, &pool, commander_ids).await;
    half_fill(&pool, deck, filler_ids).await;
    assert!(on_first_page(&app, &token, deck, "UTC", "Zzz").await >= 3);

    let (status, _) = app
        .patch(&deck_route(deck), json!({ "land_target": 0 }), Some(&token))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(on_first_page(&app, &token, deck, "UTC", "Zzz").await, 0);
}

/// A swipe time, a zone where it falls on today and one where it doesn't.
struct ZonedSwipe {
    at: DateTime<Utc>,
    today_in: &'static str,
    not_today_in: &'static str,
}

/// Picks a swipe time and zones for `now` so UTC always gives the wrong answer for one of them.
/// Every day named here has at least an hour left, so the clock can't pass its end mid-test.
///
/// `Etc/GMT+12` is 12 hours behind UTC, `Etc/GMT+6` is 6 behind and Kiritimati is 14 ahead.
fn zoned_swipe(now: DateTime<Utc>) -> ZonedSwipe {
    let midnight = now.date_naive().and_time(NaiveTime::MIN).and_utc();
    if now.hour() < 11 {
        // Yesterday in UTC, and today where the day runs from noon to noon UTC.
        ZonedSwipe {
            at: midnight.checked_sub_signed(TimeDelta::hours(1)).unwrap(),
            today_in: "Etc/GMT+12",
            not_today_in: "UTC",
        }
    } else {
        // Today in UTC, and yesterday where the day began at 10:00 UTC.
        ZonedSwipe {
            at: midnight.checked_add_signed(TimeDelta::hours(9)).unwrap(),
            today_in: "Etc/GMT+6",
            not_today_in: "Pacific/Kiritimati",
        }
    }
}

/// Adding one kind and skipping another brings the first kind forward on the day it happened,
/// counted in the zone the client names, and does nothing on any other day.
#[sqlx::test]
async fn todays_swipes_steer_the_pile_in_the_clients_zone(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let commander = lift_commander();
    let commander_ids = ids(&commander);
    let added: Vec<_> = (1..=5)
        .map(|i| card(&format!("Kept{i}")).categories(&["mill"]))
        .collect();
    let skipped: Vec<_> = (1..=5)
        .map(|i| card(&format!("Passed{i}")).categories(&["burn"]))
        .collect();
    let added_ids: Vec<_> = added.iter().map(ids).collect();
    let skipped_ids: Vec<_> = skipped.iter().map(ids).collect();
    let mut fixtures = vec![commander];
    fixtures.extend(added);
    fixtures.extend(skipped);
    fixtures.extend((1..=60).map(|i| card(&format!("Aaa{i:02}"))));
    fixtures.extend((1..=4).map(|i| card(&format!("Zzz{i:02}")).categories(&["mill"])));
    seed_cards(&pool, &fixtures).await;
    let (token, deck) = synergy_deck(&app, &pool, commander_ids).await;

    let swipe = zoned_swipe(Utc::now());
    for (second, card) in (0i64..).zip(&added_ids) {
        sqlx::query(
            "INSERT INTO deck_cards (deck_id, scryfall_data_id, oracle_id, quantity, created_at)
             VALUES ($1, $2, $3, 1, $4)",
        )
        .bind(deck)
        .bind(card.0)
        .bind(card.1)
        .bind(
            swipe
                .at
                .checked_add_signed(TimeDelta::seconds(second))
                .unwrap(),
        )
        .execute(&pool)
        .await
        .unwrap();
    }
    for card in &skipped_ids {
        sqlx::query(
            "INSERT INTO deck_card_suppressions (deck_id, oracle_id, source, suppressed_at)
             VALUES ($1, $2, 'skip', $3)",
        )
        .bind(deck)
        .bind(card.1)
        .bind(swipe.at)
        .execute(&pool)
        .await
        .unwrap();
    }
    let steered = on_first_page(&app, &token, deck, swipe.today_in, "Zzz").await;
    assert!(steered >= 3, "{}: {steered}", swipe.today_in);
    assert_eq!(
        on_first_page(&app, &token, deck, swipe.not_today_in, "Zzz").await,
        0,
        "{}: not today there",
        swipe.not_today_in
    );

    for older in [
        "UPDATE deck_cards SET created_at = created_at - interval '25 hours'",
        "UPDATE deck_card_suppressions SET suppressed_at = suppressed_at - interval '25 hours'",
    ] {
        sqlx::query(older).execute(&pool).await.unwrap();
    }
    assert_eq!(
        on_first_page(&app, &token, deck, swipe.today_in, "Zzz").await,
        0,
        "an earlier day's swipes no longer steer"
    );
}

/// Undoing a skip, or taking an added card back out, takes that swipe out of the leans. One swipe
/// left on its own leans nowhere.
#[sqlx::test]
async fn an_undone_skip_and_a_removed_add_stop_leaning(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, user) = app.register_verified("undoer").await;
    let kept = card("Kept").categories(&["mill"]);
    let passed = card("Passed").categories(&["burn"]);
    let (kept_ids, passed_ids) = (ids(&kept), ids(&passed));
    seed_cards(&pool, &[kept, passed]).await;
    let deck_id = app.create_deck(&token, "Undone", "commander").await;
    let request = GetDeckProfile {
        user_id: user.parse().unwrap(),
        deck_id,
    };
    let repo = Postgres::from_pool(pool);
    let zone: Tz = zoned_swipe(Utc::now()).today_in.parse().unwrap();
    let leaning = async || {
        let swipes = repo
            .fetch_deck_swipes(&request, SWIPE_WINDOW)
            .await
            .unwrap();
        let outcomes: Vec<SwipeOutcome> = swipes.iter().map(|swipe| swipe.outcome).collect();
        let leans = leans(swipes, Utc::now(), Some(zone), &Shortfalls::default());
        (outcomes, leans.into_keys().collect::<Vec<_>>())
    };
    let skip = async || {
        let (status, _) = app
            .post(
                &skip_deck_card_route(deck_id),
                json!({ "oracle_id": passed_ids.1 }),
                Some(&token),
            )
            .await;
        assert_eq!(status, StatusCode::NO_CONTENT, "skip");
    };
    let both = (
        vec![SwipeOutcome::Added, SwipeOutcome::Skipped],
        vec!["burn".to_owned(), "mill".to_owned()],
    );

    let (status, body) = app
        .post(
            &create_deck_card_route(deck_id),
            json!({
                "scryfall_data_id": kept_ids.0, "oracle_id": kept_ids.1,
                "quantity": 1, "board": "deck",
            }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "add: {body}");
    skip().await;
    assert_eq!(leaning().await, both);

    let (status, _) = app
        .delete(&unskip_deck_card_route(deck_id, passed_ids.1), Some(&token))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "undo the skip");
    assert_eq!(leaning().await, (vec![SwipeOutcome::Added], Vec::new()));

    skip().await;
    assert_eq!(leaning().await, both);
    let (status, _) = app
        .delete(&delete_deck_card_route(deck_id, kept_ids.0), Some(&token))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "remove the add");
    assert_eq!(leaning().await, (vec![SwipeOutcome::Skipped], Vec::new()));
}

#[sqlx::test(migrations = "./migrations")]
async fn off_survives_an_older_client_and_a_copy(pool: sqlx::PgPool) {
    let app = TestApp::new(pool);
    let (token, _) = app.register_verified("targetsoff").await;
    let (status, deck) = app
        .post(
            DECK_ROUTE,
            json!({ "name": "Off", "format": "commander", "land_target": 33, "targets_off": ["ramp", "sagas"] }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "create: {deck}");
    assert_eq!(
        deck["targets_off"],
        json!(["ramp"]),
        "an unknown name is skipped"
    );
    let id: Uuid = deck["id"].as_str().unwrap().parse().unwrap();

    for (body, land, off) in [
        (
            json!({ "targets_off": ["wipes", "lands"] }),
            33,
            json!(["lands", "wipes"]),
        ),
        (
            json!({ "name": "Older", "land_target": 35 }),
            35,
            json!(["lands", "wipes"]),
        ),
    ] {
        let (status, saved) = app.patch(&deck_route(id), body, Some(&token)).await;
        assert_eq!(status, StatusCode::OK, "save: {saved}");
        let (_, deck) = app.get(&deck_profile_route(id), Some(&token)).await;
        assert_eq!(
            (&deck["land_target"], &deck["targets_off"]),
            (&json!(land), &off)
        );
    }

    let (status, copy) = app
        .post(
            &clone_deck_route(id),
            json!({ "new_name": "Off copy" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "copy: {copy}");
    let copy_id: Uuid = copy["deck_id"].as_str().unwrap().parse().unwrap();
    let (_, copy) = app.get(&deck_profile_route(copy_id), Some(&token)).await;
    assert_eq!(
        copy["targets_off"],
        json!(["lands", "wipes"]),
        "a copy keeps them off"
    );

    let (status, _) = app
        .patch(
            &deck_route(id),
            json!({ "targets_off": null }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (_, deck) = app.get(&deck_profile_route(id), Some(&token)).await;
    assert_eq!(deck.get("targets_off"), None, "null turns every target on");
    assert_eq!(deck["land_target"], json!(35), "with its number");
}

#[sqlx::test(migrations = "./migrations")]
async fn a_shared_deck_with_lands_off_has_no_land_target(pool: sqlx::PgPool) {
    let app = TestApp::new(pool);
    let (token, _) = app.register_verified("landsoff").await;
    let (_, deck) = app
        .post(
            DECK_ROUTE,
            json!({ "name": "Shared", "format": "commander", "land_target": 33 }),
            Some(&token),
        )
        .await;
    let id: Uuid = deck["id"].as_str().unwrap().parse().unwrap();
    let (_, share) = app
        .post(&share_deck_route(id), json!({}), Some(&token))
        .await;
    let share: Uuid = share["share_token"].as_str().unwrap().parse().unwrap();

    for (off, land) in [(json!([]), Some(33)), (json!(["lands"]), None)] {
        let (status, _) = app
            .patch(&deck_route(id), json!({ "targets_off": off }), Some(&token))
            .await;
        assert_eq!(status, StatusCode::OK);
        let (status, shared) = app.get(&shared_deck_route(share), None).await;
        assert_eq!(status, StatusCode::OK, "{shared}");
        assert_eq!(shared["land_target"].as_i64(), land, "off: {off}");
    }
}
