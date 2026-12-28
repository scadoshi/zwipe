//! Tune's Cuts through the real router, with a scripted advisor in place of the model: what a
//! run returns, what the checks and the second pass drop, the saved answer, the daily and
//! monthly limits, ownership, the feature turned off, and the events a player sends back.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    reason = "a test: helpers outside #[test] fns unwrap, and a panic is the failure report"
)]

mod common;

use std::sync::Arc;

use axum::http::StatusCode;
use common::{CardFixture, TUNE_TEST_MODEL, TestApp, card, seed_cards};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;
use zwipe::domain::tune::models::Limits;
use zwipe::domain::tune::ports::NoAnswer;
use zwipe::inbound::http::rate_limits::RateLimits;
use zwipe::outbound::scripted_advisor::{Scripted, ScriptedAdvisor};
use zwipe_core::http::paths::{
    TUNE_STATUS_ROUTE, create_deck_card_route, tune_cuts_route, tune_run_events_route,
};

const COMMANDER: &str = "Isshin, Two Heavens as One";
const CHARGE: &str = "Captain's Charge";
const STONE: &str = "Slow Stone";
const SENTINEL: &str = "Lonely Sentinel";
const STUDY: &str = "Quiet Study";

/// A reason long enough to keep.
const REASON: &str = "Your attack triggers give this nothing, so it rarely earns its slot here.";

/// What one scripted call costs at the test model's price, in millionths of a US dollar.
const CALL_COST: i64 = 1_950;

fn fixtures() -> Vec<CardFixture> {
    vec![
        card(COMMANDER)
            .mana_cost("{R}{W}{B}")
            .cmc(3.0)
            .type_line("Legendary Creature — Human Samurai")
            .oracle_text(
                "If a creature attacking causes a triggered ability of a permanent you control to trigger, that ability triggers an additional time.",
            ),
        card(CHARGE)
            .mana_cost("{4}{R}")
            .cmc(5.0)
            .type_line("Sorcery")
            .oracle_text("Creatures you control get +2/+0 until end of turn."),
        card(STONE)
            .mana_cost("{5}")
            .cmc(5.0)
            .type_line("Artifact")
            .oracle_text("{T}: Add one mana of any color.")
            .categories(&["ramp"]),
        card(SENTINEL)
            .mana_cost("{3}{W}")
            .cmc(4.0)
            .type_line("Creature — Human Soldier")
            .oracle_text("Vigilance\nLonely Sentinel can't attack unless you control no other creatures."),
        card(STUDY)
            .mana_cost("{2}{U}")
            .cmc(3.0)
            .type_line("Sorcery")
            .oracle_text("Draw two cards, then discard a card.")
            .categories(&["draw"]),
    ]
}

/// A Tune test's app, its advisor, and the printing id of each seeded card by name.
struct Tune {
    app: TestApp,
    advisor: ScriptedAdvisor,
    pool: PgPool,
    cards: Vec<(String, Uuid, Uuid)>,
}

impl Tune {
    async fn new(pool: PgPool, limits: Limits) -> Self {
        let advisor = ScriptedAdvisor::new();
        let app = TestApp::with_tune(
            pool.clone(),
            &RateLimits::default().with_every_period(std::time::Duration::from_secs(3600)),
            Some(Arc::new(advisor.clone())),
            limits,
        );
        let fixtures = fixtures();
        let cards = fixtures
            .iter()
            .map(|card| (card.name().to_owned(), card.id(), card.oracle_id().unwrap()))
            .collect();
        seed_cards(&pool, &fixtures).await;
        Self {
            app,
            advisor,
            pool,
            cards,
        }
    }

    fn id(&self, name: &str) -> Uuid {
        self.cards.iter().find(|card| card.0 == name).unwrap().1
    }

    /// A commander deck led by Isshin holding `names`.
    async fn deck(&self, token: &str, deck_name: &str, names: &[&str]) -> Uuid {
        let deck_id = self.app.create_deck(token, deck_name, "commander").await;
        sqlx::query("UPDATE decks SET commander_id = $1 WHERE id = $2")
            .bind(self.id(COMMANDER))
            .bind(deck_id)
            .execute(&self.pool)
            .await
            .unwrap();
        for name in names {
            self.add(token, deck_id, name).await;
        }
        deck_id
    }

    async fn add(&self, token: &str, deck_id: Uuid, name: &str) {
        let (_, id, oracle_id) = self.cards.iter().find(|card| card.0 == name).unwrap();
        let (status, body) = self
            .app
            .post(
                &create_deck_card_route(deck_id),
                json!({"scryfall_data_id": id, "oracle_id": oracle_id, "quantity": 1}),
                Some(token),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "add {name}: {body}");
    }

    /// Scripts one run: the first pass proposing `cuts`, the second passing every name in
    /// `passing`.
    fn script(&self, cuts: &[Value], passing: &[&str]) {
        self.advisor.push(Scripted::Answer(
            json!({"plan": "Attack with many creatures.", "cuts": cuts}),
        ));
        let verdicts: Vec<Value> = passing
            .iter()
            .map(|name| json!({"name": name, "checked": "holds", "verdict": "pass"}))
            .collect();
        self.advisor
            .push(Scripted::Answer(json!({"cuts": verdicts})));
    }

    async fn cuts(&self, token: &str, deck_id: Uuid) -> (StatusCode, Value) {
        self.app
            .post(&tune_cuts_route(deck_id), json!(null), Some(token))
            .await
    }

    async fn status(&self, token: &str) -> Value {
        let (status, body) = self.app.get(TUNE_STATUS_ROUTE, Some(token)).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body
    }

    /// Each stored run as (status, tokens in, tokens out, cost), oldest first.
    async fn runs(&self) -> Vec<(String, i32, i32, i64)> {
        sqlx::query_as(
            "SELECT status, tokens_in, tokens_out, cost_micro_usd FROM tune_runs ORDER BY created_at",
        )
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }
}

fn cut(name: &str, metrics: &[&str]) -> Value {
    json!({"card": 1, "name": name, "reason": REASON, "metrics": metrics})
}

fn charge() -> Value {
    cut(CHARGE, &["mana_curve"])
}

fn stone() -> Value {
    cut(STONE, &["card_roles", "CARD_TARGETS", "types"])
}

fn default_limits() -> Limits {
    Limits::new(3, 50)
}

#[sqlx::test]
async fn a_run_asks_twice_and_returns_the_cuts_that_pass(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.app.register_verified("tuner").await;
    let deck_id = tune
        .deck(&token, "Two Heavens", &[CHARGE, STONE, SENTINEL])
        .await;
    assert_eq!(
        tune.status(&token).await,
        json!({"enabled": true, "runs_left": 3, "paused": false})
    );

    tune.script(&[charge(), stone()], &[CHARGE, STONE]);
    let (status, body) = tune.cuts(&token, deck_id).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["outcome"], "cuts");
    assert_eq!(body["fresh"], true);
    assert_eq!(body["runs_left"], 2);
    assert!(body["run_id"].as_str().unwrap().parse::<Uuid>().is_ok());
    assert_eq!(
        body["cuts"],
        json!([
            {"scryfall_data_id": tune.id(CHARGE), "reason": REASON, "charts": ["mana_curve"]},
            {"scryfall_data_id": tune.id(STONE), "reason": REASON, "charts": ["card_roles", "card_targets"]},
        ])
    );

    let requests = tune.advisor.requests();
    assert_eq!(requests.len(), 2, "one call to propose, one to check");
    let brief = &requests[0].user;
    assert!(
        brief.starts_with("<deck_labels>\nname: \"Two Heavens\"\n"),
        "{brief}"
    );
    assert!(
        brief.contains("Format: commander. 4 of 100 cards."),
        "{brief}"
    );
    assert!(brief.contains(&format!("<commander>\n{COMMANDER} | {{R}}{{W}}{{B}} | ")));
    assert!(
        !brief.contains(&format!("#1 {COMMANDER}")),
        "the commander is not a card to cut"
    );
    assert!(
        brief.contains(
            "Lonely Sentinel | {3}{W} | Creature — Human Soldier\n(1) Vigilance\n(2) Lonely"
        ),
        "abilities are numbered: {brief}"
    );
    assert!(
        brief.contains(
            "Slow Stone | {5} | Artifact | roles: ramp\nramp count: the deck has 1 against a target of 10, under target\n{T}: Add"
        ),
        "{brief}"
    );
    assert!(brief.contains("(commander included): no creature type appears four or more times\n"));
    assert!(brief.contains("deck colors: WBR, every one of them fully part of the deck\n"));
    assert!(brief.ends_with("Which cards would this deck miss least?"));
    assert!(requests[0].system.contains("Pick up to 8 cards to cut"));
    assert!(
        requests[1]
            .system
            .starts_with("You are checking a deck-building assistant's work")
    );
    let check = &requests[1].user;
    assert!(
        check.starts_with(brief.as_str()),
        "the second pass reads what the first did"
    );
    assert!(check.contains("<cuts_to_check>\n<cut>\n#"), "{check}");
    assert!(check.contains(&format!("\nreason: {REASON}\n</cut>")));
    assert!(check.ends_with("Check each cut."));
    assert_ne!(requests[0].schema, requests[1].schema);

    assert_eq!(
        tune.runs().await,
        [("ok".to_owned(), 24_000, 3_000, CALL_COST * 2)],
        "both calls' tokens and cost on the one run"
    );
    let stored: (String, String, String) =
        sqlx::query_as("SELECT model, prompt_version, feature FROM tune_runs")
            .fetch_one(&tune.pool)
            .await
            .unwrap();
    assert_eq!(
        stored,
        (
            TUNE_TEST_MODEL.to_owned(),
            "cuts-8".to_owned(),
            "cuts".to_owned()
        )
    );
    assert_eq!(tune.status(&token).await["runs_left"], 2);
}

#[sqlx::test]
async fn the_checks_and_the_second_pass_drop_what_does_not_hold_up(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.app.register_verified("tuner").await;
    let deck_id = tune
        .deck(&token, "Two Heavens", &[CHARGE, STONE, SENTINEL, STUDY])
        .await;

    let mut wrong_number = charge();
    wrong_number["card"] = json!(57);
    let mut short_reason = stone();
    short_reason["reason"] = json!("Too slow.");
    tune.script(
        &[
            wrong_number,
            cut("Black Lotus", &[]),
            short_reason,
            charge(),
            cut(COMMANDER, &[]),
            cut(STUDY, &["color_pie", "types"]),
            cut(SENTINEL, &[]),
        ],
        &["#1 CAPTAIN'S CHARGE", SENTINEL],
    );
    let (status, body) = tune.cuts(&token, deck_id).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["cuts"],
        json!([
            {"scryfall_data_id": tune.id(CHARGE), "reason": REASON, "charts": ["mana_curve"]},
            {"scryfall_data_id": tune.id(SENTINEL), "reason": REASON, "charts": []},
        ]),
        "the wrong number is fixed by the name; Quiet Study got no pass from the second call"
    );

    let check = &tune.advisor.requests()[1].user;
    let checked = check.split("<cuts_to_check>").nth(1).unwrap();
    for sent in [CHARGE, STUDY, SENTINEL] {
        assert!(checked.contains(&format!(" {sent}")), "{sent}: {checked}");
    }
    for dropped in ["Black Lotus", STONE] {
        assert!(
            !checked.contains(&format!(" {dropped}")),
            "{dropped} went to the second pass"
        );
    }

    let notes: Value = sqlx::query_scalar("SELECT answer -> 'notes' FROM tune_runs")
        .fetch_one(&tune.pool)
        .await
        .unwrap();
    let notes: Vec<&str> = notes
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap())
        .collect();
    assert_eq!(notes.len(), 9, "{notes:?}");
    assert_eq!(notes[0], "fixed: said #57 but named Captain's Charge (#3)");
    assert!(notes[1].contains("\"Black Lotus\", which is not in the deck"));
    assert!(notes[3].contains("Slow Stone has no real reason"));
    assert!(notes[5].contains("Captain's Charge named twice"));
    assert!(
        notes[6].contains("which is not in the deck"),
        "the commander: {}",
        notes[6]
    );
    assert_eq!(notes[8], "verify dropped: Quiet Study");
}

#[sqlx::test]
async fn an_unchanged_deck_is_served_its_saved_answer_and_uses_no_run(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.app.register_verified("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;

    tune.script(&[charge()], &[CHARGE]);
    let (_, first) = tune.cuts(&token, deck_id).await;
    let (status, second) = tune.cuts(&token, deck_id).await;
    assert_eq!(status, StatusCode::OK, "{second}");
    assert_eq!(second["fresh"], false);
    assert_eq!(second["run_id"], first["run_id"]);
    assert_eq!(second["cuts"], first["cuts"]);
    assert_eq!(second["runs_left"], 2);
    assert_eq!(
        tune.advisor.requests().len(),
        2,
        "the second request called no model"
    );
    assert_eq!(tune.runs().await.len(), 1);

    tune.add(&token, deck_id, SENTINEL).await;
    tune.script(&[stone()], &[STONE]);
    let (_, changed) = tune.cuts(&token, deck_id).await;
    assert_eq!(changed["fresh"], true, "{changed}");
    assert_ne!(changed["run_id"], first["run_id"]);
    assert_eq!(changed["runs_left"], 1);
}

#[sqlx::test]
async fn the_fourth_run_in_a_day_is_refused(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.app.register_verified("tuner").await;
    let hands = [
        &[CHARGE][..],
        &[CHARGE, STONE],
        &[CHARGE, SENTINEL],
        &[CHARGE, STUDY],
    ];
    let mut decks = Vec::new();
    for (at, hand) in hands.iter().enumerate() {
        decks.push(tune.deck(&token, &format!("Deck {at}"), hand).await);
    }
    for (left, deck_id) in [2, 1, 0].into_iter().zip(&decks) {
        tune.script(&[charge()], &[CHARGE]);
        let (_, body) = tune.cuts(&token, *deck_id).await;
        assert_eq!(body["runs_left"], left, "{body}");
    }

    let (status, body) = tune.cuts(&token, decks[3]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"outcome": "no_runs_left"}));
    assert_eq!(
        tune.advisor.requests().len(),
        6,
        "the refused request called no model"
    );
    assert_eq!(tune.status(&token).await["runs_left"], 0);

    let (_, saved) = tune.cuts(&token, decks[0]).await;
    assert_eq!(
        saved["fresh"], false,
        "a saved answer needs no run: {saved}"
    );

    let (other, _) = tune.app.register_verified("other").await;
    assert_eq!(
        tune.status(&other).await["runs_left"],
        3,
        "runs are per account"
    );

    sqlx::query("UPDATE tune_runs SET created_at = created_at - INTERVAL '1 day'")
        .execute(&tune.pool)
        .await
        .unwrap();
    assert_eq!(
        tune.status(&token).await["runs_left"],
        3,
        "a new UTC day starts over"
    );
}

#[sqlx::test]
async fn the_monthly_cap_pauses_tune_for_everyone(pool: PgPool) {
    // A cap of zero dollars is reached by the first run that costs anything.
    let tune = Tune::new(pool, Limits::new(3, 0)).await;
    let (token, user_id) = tune.app.register_verified("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE]).await;
    assert_eq!(
        tune.status(&token).await["paused"],
        true,
        "nothing is left under a zero cap"
    );

    let roomy = Tune {
        app: TestApp::with_tune(
            tune.pool.clone(),
            &RateLimits::default().with_every_period(std::time::Duration::from_secs(3600)),
            Some(Arc::new(tune.advisor.clone())),
            Limits::new(3, 1),
        ),
        advisor: tune.advisor.clone(),
        pool: tune.pool.clone(),
        cards: tune.cards.clone(),
    };
    assert_eq!(roomy.status(&token).await["paused"], false);
    sqlx::query(
        "INSERT INTO tune_runs (id, user_id, feature, deck_fingerprint, prompt_version, model, \
         cost_micro_usd, status) VALUES ($1, $2, 'cuts', 'f', 'cuts-0', 'm', 1000000, 'failed')",
    )
    .bind(Uuid::new_v4())
    .bind(user_id.parse::<Uuid>().unwrap())
    .execute(&roomy.pool)
    .await
    .unwrap();
    assert_eq!(
        roomy.status(&token).await,
        json!({"enabled": true, "runs_left": 3, "paused": true}),
        "a failed run's cost counts toward the month and not the day"
    );
    let (status, body) = roomy.cuts(&token, deck_id).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"outcome": "paused"}));
    assert!(
        roomy.advisor.requests().is_empty(),
        "a paused request called no model"
    );

    sqlx::query("UPDATE tune_runs SET created_at = created_at - INTERVAL '32 days'")
        .execute(&roomy.pool)
        .await
        .unwrap();
    assert_eq!(
        roomy.status(&token).await["paused"],
        false,
        "a new month starts over"
    );
}

#[sqlx::test]
async fn another_accounts_deck_is_not_found_and_calls_no_model(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (owner, _) = tune.app.register_verified("owner").await;
    let (stranger, _) = tune.app.register_verified("stranger").await;
    let deck_id = tune.deck(&owner, "Two Heavens", &[CHARGE]).await;

    let (status, body) = tune.cuts(&stranger, deck_id).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    let (status, _) = tune.cuts(&stranger, Uuid::new_v4()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = tune
        .app
        .post(&tune_cuts_route(deck_id), json!(null), None)
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(tune.advisor.requests().len(), 0);
    assert_eq!(tune.runs().await.len(), 0);
    assert_eq!(tune.status(&stranger).await["runs_left"], 3);
}

#[sqlx::test]
async fn with_no_key_tune_is_off(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, _) = app.register_verified("tuner").await;
    let deck_id = app.create_deck(&token, "Two Heavens", "commander").await;

    let (status, body) = app.get(TUNE_STATUS_ROUTE, Some(&token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({"enabled": false, "runs_left": 0, "paused": false})
    );
    let (status, body) = app
        .post(&tune_cuts_route(deck_id), json!(null), Some(&token))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"outcome": "off"}));
    let runs: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tune_runs")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(runs, 0);
}

#[sqlx::test]
async fn a_failed_run_shows_no_cuts_keeps_its_cost_and_gives_the_run_back(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.app.register_verified("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;
    let proposal = json!({"plan": "p", "cuts": [charge()]});

    // The second call's answer doesn't parse: nothing is shown unchecked.
    tune.advisor.push(Scripted::Answer(proposal.clone()));
    tune.advisor
        .push(Scripted::Answer(json!({"verdicts": "all fine"})));
    let (status, body) = tune.cuts(&token, deck_id).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{body}");

    // The second call is refused.
    tune.advisor.push(Scripted::Answer(proposal.clone()));
    tune.advisor.push(Scripted::NoAnswer(NoAnswer::Refused));
    let (status, _) = tune.cuts(&token, deck_id).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);

    // The first call is cut off, so there is no second.
    tune.advisor.push(Scripted::NoAnswer(NoAnswer::CutOff));
    let (status, _) = tune.cuts(&token, deck_id).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);

    // The script is empty: the service can't be reached.
    let (status, _) = tune.cuts(&token, deck_id).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);

    assert_eq!(
        tune.runs().await,
        [
            ("failed".to_owned(), 24_000, 3_000, CALL_COST * 2),
            ("failed".to_owned(), 24_000, 3_000, CALL_COST * 2),
            ("failed".to_owned(), 12_000, 1_500, CALL_COST),
            ("failed".to_owned(), 0, 0, 0),
        ]
    );
    assert_eq!(
        tune.status(&token).await["runs_left"],
        3,
        "a failed run uses none"
    );

    // A first pass that proposes nothing worth keeping is a finished run with no second call.
    tune.advisor
        .push(Scripted::Answer(json!({"plan": "p", "cuts": []})));
    let (status, body) = tune.cuts(&token, deck_id).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["cuts"], json!([]));
    assert_eq!(body["runs_left"], 2);
    assert_eq!(tune.advisor.requests().len(), 7);
}

#[sqlx::test]
async fn events_are_recorded_for_the_owners_own_cuts_only(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.app.register_verified("tuner").await;
    let (stranger, _) = tune.app.register_verified("stranger").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;
    tune.script(&[charge()], &[CHARGE]);
    let (_, body) = tune.cuts(&token, deck_id).await;
    let run_id: Uuid = body["run_id"].as_str().unwrap().parse().unwrap();
    let events = tune_run_events_route(run_id);
    let event =
        |name: &str, action: &str| json!({"scryfall_data_id": tune.id(name), "action": action});

    for action in ["more", "cut", "undo", "keep"] {
        let (status, body) = tune
            .app
            .post(&events, event(CHARGE, action), Some(&token))
            .await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{action}: {body}");
    }
    let recorded: Vec<(Uuid, Uuid, String)> =
        sqlx::query_as("SELECT run_id, scryfall_data_id, action FROM tune_events ORDER BY id")
            .fetch_all(&tune.pool)
            .await
            .unwrap();
    let actions: Vec<&str> = recorded.iter().map(|event| event.2.as_str()).collect();
    assert_eq!(actions, ["more", "cut", "undo", "keep"]);
    assert!(
        recorded
            .iter()
            .all(|event| event.0 == run_id && event.1 == tune.id(CHARGE))
    );

    let refused = [
        (
            &events,
            event(CHARGE, "cut"),
            Some(stranger.as_str()),
            StatusCode::NOT_FOUND,
        ),
        (
            &events,
            event(STONE, "cut"),
            Some(token.as_str()),
            StatusCode::NOT_FOUND,
        ),
        (
            &events,
            event(CHARGE, "burn"),
            Some(token.as_str()),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            &events,
            event(CHARGE, "cut"),
            None,
            StatusCode::UNAUTHORIZED,
        ),
    ];
    for (path, body, who, expected) in refused {
        let (status, reply) = tune.app.post(path, body.clone(), who).await;
        assert_eq!(status, expected, "{body}: {reply}");
    }
    let unknown_run = tune_run_events_route(Uuid::new_v4());
    let (status, _) = tune
        .app
        .post(&unknown_run, event(CHARGE, "cut"), Some(&token))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tune_events")
        .fetch_one(&tune.pool)
        .await
        .unwrap();
    assert_eq!(count, 4, "a refused event records nothing");
}
