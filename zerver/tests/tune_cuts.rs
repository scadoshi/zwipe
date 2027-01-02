//! Tune's Cuts through the real router, with a scripted advisor in place of the model: a run
//! that answers at once and is read while it works, what the code and each cut's check drop,
//! the saved answer, the daily and monthly limits, ownership, the feature turned off, who it is
//! open to and the runs a grant carries, runs that fail or are lost, the events a player sends
//! back and the ratings they give, a run with no check of each cut, a proposal asked again or
//! refused, and a deck read from a shortlist.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    reason = "a test: helpers outside #[test] fns unwrap, and a panic is the failure report"
)]

mod common;

use std::sync::Arc;
use std::time::Duration;

use axum::http::{Method, StatusCode};
use common::{
    CardFixture, TestApp, WORKSHOP_TEST_DOWN_FOR, WORKSHOP_TEST_MODEL, WORKSHOP_TEST_OPERATOR,
    card, seed_cards,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;
use zwipe::domain::access;
use zwipe::domain::access::models::{GrantOutcome, NewGrant, Source};
use zwipe::domain::tune::models;
use zwipe::domain::tune::models::{Audience, Feature, Limits, Reservation, RunKey};
use zwipe::domain::tune::ports::{
    AdvisorRequest, Checking, Effort, NoAnswer, Thinking, TuneRepository,
};
use zwipe::domain::tune::pricing::cost_micro_usd;
use zwipe::inbound::http::rate_limits::{Limit, RateLimits};
use zwipe::outbound::scripted_advisor::{Scripted, ScriptedAdvisor, checked_card, verdict};
use zwipe::outbound::sqlx::postgres::Postgres;
use zwipe_core::http::paths::{
    TUNE_STATUS_ROUTE, TUNE_WANT_MORE_ROUTE, create_deck_card_route, delete_deck_card_route,
    tune_adds_route, tune_cuts_route, tune_run_events_route, tune_run_ratings_route,
    tune_run_route, update_deck_card_route,
};

const COMMANDER: &str = "Isshin, Two Heavens as One";
const CHARGE: &str = "Captain's Charge";
const STONE: &str = "Slow Stone";
const SENTINEL: &str = "Lonely Sentinel";
const STUDY: &str = "Quiet Study";

/// Cards that only fill a deck out to a size Cuts runs on. They cost the most and sort last, so
/// the cards a test names keep their numbers.
const FILLERS: [&str; 10] = [
    "Spare Banner 01",
    "Spare Banner 02",
    "Spare Banner 03",
    "Spare Banner 04",
    "Spare Banner 05",
    "Spare Banner 06",
    "Spare Banner 07",
    "Spare Banner 08",
    "Spare Banner 09",
    "Spare Banner 10",
];

/// A reason long enough to keep.
const REASON: &str = "Your attack triggers give this nothing, so it rarely earns its slot here.";

/// How long a test waits for a run to get somewhere before it gives up.
const PATIENCE: Duration = Duration::from_secs(10);

/// What one scripted call costs at the test model's price, in millionths of a US dollar.
const CALL_COST: i64 = 1_950;

fn fixtures() -> Vec<CardFixture> {
    let fillers = FILLERS.iter().map(|name| {
        card(name)
            .mana_cost("{9}")
            .cmc(9.0)
            .type_line("Artifact")
            .oracle_text("This does nothing.")
    });
    let mut cards = named_fixtures();
    cards.extend(fillers);
    cards
}

fn named_fixtures() -> Vec<CardFixture> {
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

/// Limits that never refill within a test, except on reading a run, which a test does as often
/// as it likes.
fn rate_limits() -> RateLimits {
    RateLimits {
        tune_progress: Limit {
            period: Duration::from_millis(1),
            burst: 10_000,
        },
        ..RateLimits::default().with_every_period(Duration::from_secs(3600))
    }
}

impl Tune {
    async fn new(pool: PgPool, limits: Limits) -> Self {
        Self::with_advisor(pool, limits, ScriptedAdvisor::new()).await
    }

    /// A Tune whose advisor takes no step until the test lets it.
    async fn held(pool: PgPool) -> Self {
        Self::with_advisor(pool, default_limits(), ScriptedAdvisor::held()).await
    }

    async fn with_advisor(pool: PgPool, limits: Limits, advisor: ScriptedAdvisor) -> Self {
        Self::open_to(pool, limits, advisor, Audience::Granted).await
    }

    /// A Tune open to `audience`.
    async fn open_to(
        pool: PgPool,
        limits: Limits,
        advisor: ScriptedAdvisor,
        audience: Audience,
    ) -> Self {
        let checking = Checking {
            each_cut: true,
            model: WORKSHOP_TEST_MODEL.to_owned(),
        };
        let models = (WORKSHOP_TEST_MODEL, checking);
        Self::with_models(pool, limits, advisor, audience, models).await
    }

    /// A Tune whose proposals and checks are asked of `models`.
    async fn with_models(
        pool: PgPool,
        limits: Limits,
        advisor: ScriptedAdvisor,
        audience: Audience,
        models: (&str, Checking),
    ) -> Self {
        let app = TestApp::with_tune_models(
            pool.clone(),
            &rate_limits(),
            Some(Arc::new(advisor.clone())),
            limits,
            audience,
            models,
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

    /// A verified account that holds a Tune grant with no daily number of its own, so it runs
    /// under the test's limits. Returns its token and id.
    async fn tuner(&self, username: &str) -> (String, String) {
        let (token, user_id) = self.app.register_verified(username).await;
        self.grant(&user_id, None).await;
        (token, user_id)
    }

    /// Gives `user_id` a Tune grant of `daily_runs` a day, or of the free number.
    async fn grant(&self, user_id: &str, daily_runs: Option<u32>) {
        let outcome = access::services::Service::new(Postgres::from_pool(self.pool.clone()))
            .grant(&NewGrant {
                user_id: user_id.parse().unwrap(),
                feature: access::models::Feature::Tune,
                source: Source::Admin,
                expires_at: None,
                daily_runs: daily_runs.map(|runs| runs.try_into().unwrap()),
                note: None,
                external_ref: None,
            })
            .await
            .unwrap();
        assert!(matches!(outcome, GrantOutcome::Granted(_)), "{outcome:?}");
    }

    fn id(&self, name: &str) -> Uuid {
        self.cards.iter().find(|card| card.0 == name).unwrap().1
    }

    /// A commander deck led by Isshin holding `names` and every filler.
    async fn deck(&self, token: &str, deck_name: &str, names: &[&str]) -> Uuid {
        let deck_id = self.small_deck(token, deck_name, names).await;
        for name in FILLERS {
            let (_, id, oracle_id) = self.cards.iter().find(|card| card.0 == name).unwrap();
            sqlx::query(
                "INSERT INTO deck_cards (deck_id, scryfall_data_id, oracle_id, quantity)
                 VALUES ($1, $2, $3, 1)",
            )
            .bind(deck_id)
            .bind(id)
            .bind(oracle_id)
            .execute(&self.pool)
            .await
            .unwrap();
        }
        deck_id
    }

    /// A commander deck led by Isshin holding only `names`.
    async fn small_deck(&self, token: &str, deck_name: &str, names: &[&str]) -> Uuid {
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

    async fn remove(&self, token: &str, deck_id: Uuid, name: &str) {
        let route = delete_deck_card_route(deck_id, self.id(name));
        let (status, body) = self
            .app
            .send(Method::DELETE, &route, None, Some(token))
            .await;
        assert!(status.is_success(), "remove {name}: {status} {body}");
    }

    /// Sets how many copies of `name` the deck's main board holds.
    async fn hold(&self, deck_id: Uuid, name: &str, copies: i32) {
        let held = sqlx::query(
            "UPDATE deck_cards SET quantity = $3 WHERE deck_id = $1 AND scryfall_data_id = $2",
        )
        .bind(deck_id)
        .bind(self.id(name))
        .bind(copies)
        .execute(&self.pool)
        .await
        .unwrap();
        assert_eq!(held.rows_affected(), 1, "the deck holds {name}");
    }

    async fn move_to(&self, token: &str, deck_id: Uuid, name: &str, board: &str) {
        let route = update_deck_card_route(deck_id, self.id(name));
        let (status, body) = self
            .app
            .send(
                Method::PATCH,
                &route,
                Some(json!({"board": board})),
                Some(token),
            )
            .await;
        assert!(
            status.is_success(),
            "move {name} to {board}: {status} {body}"
        );
    }

    /// Scripts one run: the proposal naming `cuts`, and the check of every card in `passing`
    /// passing. Any other cut fails its check, and a refill finds nothing more.
    fn script(&self, cuts: &[Value], passing: &[&str]) {
        self.advisor.push(Scripted::Answer(
            json!({"plan": "Attack with many creatures.", "cuts": cuts}),
        ));
        for name in passing {
            self.advisor.check(name, Scripted::Answer(verdict("pass")));
        }
    }

    /// The cards the advisor was asked to check so far, by name, sorted.
    fn checked(&self) -> Vec<String> {
        let mut checked: Vec<String> = self
            .advisor
            .requests()
            .iter()
            .filter_map(|request| checked_card(&request.user).map(ToOwned::to_owned))
            .collect();
        checked.sort();
        checked
    }

    async fn cuts(&self, token: &str, deck_id: Uuid) -> (StatusCode, Value) {
        self.app
            .post(&tune_cuts_route(deck_id), json!(null), Some(token))
            .await
    }

    /// Run `run_id` as its owner reads it.
    async fn run(&self, token: &str, run_id: &str) -> Value {
        let run_id: Uuid = run_id.parse().unwrap();
        let (status, body) = self.app.get(&tune_run_route(run_id), Some(token)).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body
    }

    /// Reads run `run_id` until `there` holds for it, and returns that reading.
    async fn wait_for(&self, token: &str, run_id: &str, there: impl Fn(&Value) -> bool) -> Value {
        let started = std::time::Instant::now();
        loop {
            let run = self.run(token, run_id).await;
            if there(&run) {
                return run;
            }
            assert!(
                started.elapsed() < PATIENCE,
                "the run never got there: {run}"
            );
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    /// Starts a run on `deck_id` and reads it until it is no longer running. Returns the run's
    /// id and its last reading.
    async fn finished(&self, token: &str, deck_id: Uuid) -> (String, Value) {
        let (status, body) = self.cuts(token, deck_id).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body.get("outcome"), Some(&json!("running")), "{body}");
        let run_id = body
            .get("run_id")
            .and_then(Value::as_str)
            .unwrap()
            .to_owned();
        let run = self
            .wait_for(token, &run_id, |run| run["state"] != "running")
            .await;
        (run_id, run)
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
async fn a_run_proposes_checks_each_cut_and_shows_the_ones_that_pass(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune
        .deck(&token, "Two Heavens", &[CHARGE, STONE, SENTINEL])
        .await;
    assert_eq!(
        tune.status(&token).await,
        json!({"enabled": true, "runs_left": 3, "paused": false})
    );

    tune.script(&[charge(), stone()], &[CHARGE, STONE]);
    let (_, run) = tune.finished(&token, deck_id).await;
    let started_at = run["started_at"].as_str().unwrap();
    assert!(
        started_at.parse::<chrono::DateTime<chrono::Utc>>().is_ok(),
        "{started_at}"
    );
    assert_eq!(
        run,
        json!({
            "state": "done",
            "stage": "checking",
            "candidates": 2,
            "checked": 2,
            "to_check": 2,
            "started_at": started_at,
            "cuts": [
                {"scryfall_data_id": tune.id(CHARGE), "reason": REASON, "charts": ["mana_curve"]},
                {"scryfall_data_id": tune.id(STONE), "reason": REASON, "charts": ["card_roles", "card_targets"]},
            ],
            "runs_left": 2,
        })
    );

    let requests = tune.advisor.requests();
    assert_eq!(
        requests.len(),
        4,
        "one call to propose, one to check each cut, one to refill a list of two"
    );
    let brief = &requests[0].user;
    assert!(
        brief.starts_with("<deck_labels>\nname: \"Two Heavens\"\n"),
        "{brief}"
    );
    assert!(
        brief.contains("Format: commander. 14 of 100 cards."),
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
            "Slow Stone | {5} | Artifact | roles: ramp\nramp count: the deck has 1. The player set no ramp target; the format default is 10, which is not a reason to cut on its own\n{T}: Add"
        ),
        "{brief}"
    );
    assert!(brief.contains("(commander included): no creature type appears four or more times\n"));
    assert!(brief.contains("deck colors: WBR, every one of them fully part of the deck\n"));
    assert!(brief.ends_with("Which cards would this deck miss least?"));
    assert!(requests[0].system.contains("Pick up to 8 cards to cut"));
    assert_eq!(
        (requests[0].effort, requests[0].max_tokens),
        (Effort::Low, 16_000)
    );
    let checks: Vec<&AdvisorRequest> = requests
        .iter()
        .filter(|request| checked_card(&request.user).is_some())
        .collect();
    assert_eq!(tune.checked(), [CHARGE, STONE]);
    for check in &checks {
        assert!(
            check
                .system
                .starts_with("You are checking one line of a deck-building assistant's work")
        );
        assert_eq!((check.effort, check.max_tokens), (Effort::Medium, 8_000));
        assert_ne!(check.schema, requests[0].schema);
        let check = &check.user;
        assert!(
            check.starts_with("Format: commander. 14 of 100 cards.\n\n<commander>\n"),
            "{check}"
        );
        assert!(check.contains("<other_cards>\n"), "{check}");
        assert!(check.contains("<cut_to_check>\n#"), "{check}");
        assert!(check.contains(&format!("\nreason: {REASON}\n</cut_to_check>")));
        assert!(check.ends_with("Check this cut."));
    }
    let refill = &requests[3];
    assert!(
        refill.user.starts_with(brief.as_str()),
        "the refill reads what the proposal did"
    );
    assert!(
        refill.user.ends_with(&format!(
            "do not name any of them again: {CHARGE}; {STONE}. Name the next 6 cards this deck would miss least, weakest first, by the same rules."
        )),
        "{}",
        refill.user
    );
    assert_eq!(refill.effort, Effort::Medium, "the refill is the slow path");
    assert_eq!(
        tune.runs().await,
        [("ok".to_owned(), 48_000, 6_000, CALL_COST * 4)],
        "every call's tokens and cost on the one run"
    );
    let stored: (String, String, String) =
        sqlx::query_as("SELECT model, prompt_version, feature FROM tune_runs")
            .fetch_one(&tune.pool)
            .await
            .unwrap();
    assert_eq!(
        stored,
        (
            WORKSHOP_TEST_MODEL.to_owned(),
            "cuts-21".to_owned(),
            "cuts".to_owned()
        )
    );
    assert_eq!(tune.status(&token).await["runs_left"], 2);
}

#[sqlx::test]
async fn the_code_and_each_cuts_own_check_drop_what_does_not_hold_up(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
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
        &["CAPTAIN'S CHARGE", SENTINEL],
    );
    tune.advisor
        .check(STUDY, Scripted::NoAnswer(NoAnswer::Refused));
    let (_, run) = tune.finished(&token, deck_id).await;
    assert_eq!(run["state"], "done", "{run}");
    assert_eq!(
        (&run["candidates"], &run["to_check"], &run["checked"]),
        (&json!(7), &json!(3), &json!(3)),
        "seven proposed, three left after the code's checks, each of them checked: {run}"
    );
    assert_eq!(
        run["cuts"],
        json!([
            {"scryfall_data_id": tune.id(CHARGE), "reason": REASON, "charts": ["mana_curve"]},
            {"scryfall_data_id": tune.id(SENTINEL), "reason": REASON, "charts": []},
        ]),
        "the wrong number is fixed by the name; Quiet Study's check gave no answer"
    );

    let mut sent = [CHARGE, STUDY, SENTINEL];
    sent.sort_unstable();
    assert_eq!(
        tune.checked(),
        sent,
        "Black Lotus and Slow Stone were never checked"
    );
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
    assert_eq!(notes.len(), 10, "{notes:?}");
    assert_eq!(notes[0], "fixed: said #57 but named Captain's Charge (#3)");
    assert!(notes[1].contains("\"Black Lotus\", which is not in the deck"));
    assert!(notes[3].contains("Slow Stone has no real reason"));
    assert!(notes[5].contains("Captain's Charge named twice"));
    assert!(
        notes[6].contains("which is not in the deck"),
        "the commander: {}",
        notes[6]
    );
    assert_eq!(notes[8], "verify: no answer for Quiet Study, dropped");
    assert_eq!(
        notes[9],
        "refill: model named 0, 0 new after checks, 0 kept"
    );
}

#[sqlx::test]
async fn an_unchanged_deck_is_served_its_saved_answer_and_uses_no_run(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;

    tune.script(&[charge()], &[CHARGE]);
    let (first_id, first) = tune.finished(&token, deck_id).await;
    let (status, second) = tune.cuts(&token, deck_id).await;
    assert_eq!(status, StatusCode::OK, "{second}");
    assert_eq!(
        second,
        json!({
            "outcome": "cuts",
            "run_id": first_id,
            "cuts": first["cuts"],
            "runs_left": 2,
            "fresh": false,
        })
    );
    assert_eq!(
        tune.advisor.requests().len(),
        3,
        "the second request called no model"
    );
    assert_eq!(tune.runs().await.len(), 1);

    tune.add(&token, deck_id, SENTINEL).await;
    tune.script(&[stone()], &[STONE]);
    let (_, changed) = tune.cuts(&token, deck_id).await;
    assert_eq!(
        changed["outcome"], "running",
        "a changed deck is a new run: {changed}"
    );
    assert_ne!(changed["run_id"], json!(first_id));
    assert_eq!(changed["runs_left"], 1);
}

#[sqlx::test]
async fn the_fourth_run_in_a_day_is_refused(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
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
        let (_, run) = tune.finished(&token, *deck_id).await;
        assert_eq!(run["state"], "done", "{run}");
        assert_eq!(run["runs_left"], left, "{run}");
    }

    let (status, body) = tune.cuts(&token, decks[3]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"outcome": "no_runs_left"}));
    assert_eq!(
        tune.advisor.requests().len(),
        9,
        "the refused request called no model"
    );
    assert_eq!(tune.status(&token).await["runs_left"], 0);

    let (_, saved) = tune.cuts(&token, decks[0]).await;
    assert_eq!(
        saved["fresh"], false,
        "a saved answer needs no run: {saved}"
    );

    let (other, _) = tune.tuner("other").await;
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
    let (token, user_id) = tune.tuner("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE]).await;
    assert_eq!(
        tune.status(&token).await["paused"],
        true,
        "nothing is left under a zero cap"
    );

    let roomy = Tune {
        app: TestApp::with_tune(
            tune.pool.clone(),
            &rate_limits(),
            Some(Arc::new(tune.advisor.clone())),
            Limits::new(3, 1),
            Audience::Granted,
        ),
        advisor: tune.advisor.clone(),
        pool: tune.pool.clone(),
        cards: tune.cards.clone(),
    };
    assert_eq!(roomy.status(&token).await["paused"], false);
    sqlx::query(
        "WITH run AS ( \
           INSERT INTO tune_runs (id, user_id, feature, deck_fingerprint, prompt_version, model, \
             cost_micro_usd, status) \
           VALUES ($1, $2, 'cuts', 'f', 'cuts-0', 'm', 1000000, 'failed') RETURNING *) \
         INSERT INTO workshop_usage (run_id, feature, model, cost_micro_usd) \
         SELECT id, feature, model, cost_micro_usd FROM run",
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

    sqlx::query("UPDATE workshop_usage SET created_at = created_at - INTERVAL '32 days'")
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
    let (owner, _) = tune.tuner("owner").await;
    let (stranger, _) = tune.tuner("stranger").await;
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
async fn an_account_with_no_grant_finds_tune_off_and_a_grant_turns_it_on(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, user_id) = tune.app.register_verified("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;
    let off = json!({"enabled": false, "runs_left": 0, "paused": false});
    let events = |run_id: Uuid| tune_run_events_route(run_id);
    let cut_charge = json!({"scryfall_data_id": tune.id(CHARGE), "action": "cut"});

    assert_eq!(tune.status(&token).await, off);
    let (status, body) = tune.cuts(&token, deck_id).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"outcome": "off"}));
    let (status, _) = tune
        .app
        .post(&events(Uuid::new_v4()), cut_charge.clone(), Some(&token))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(tune.advisor.requests().is_empty(), "no model was called");
    assert_eq!(tune.runs().await.len(), 0);

    tune.grant(&user_id, None).await;
    assert_eq!(
        tune.status(&token).await,
        json!({"enabled": true, "runs_left": 3, "paused": false})
    );
    tune.script(&[charge()], &[CHARGE]);
    let (run_id, run) = tune.finished(&token, deck_id).await;
    assert_eq!(run["state"], "done", "{run}");
    assert_eq!(run["runs_left"], 2, "{run}");
    let run_uuid: Uuid = run_id.parse().unwrap();
    let (status, body) = tune
        .app
        .post(&events(run_uuid), cut_charge.clone(), Some(&token))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");

    let revoked = access::services::Service::new(Postgres::from_pool(tune.pool.clone()))
        .revoke(user_id.parse().unwrap(), access::models::Feature::Tune)
        .await
        .unwrap();
    assert!(revoked.is_some());
    assert_eq!(tune.status(&token).await, off);
    let (status, body) = tune.cuts(&token, deck_id).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({"outcome": "off"}),
        "not even the saved answer is served"
    );
    let still = tune.run(&token, &run_id).await;
    assert_eq!(still["state"], "done", "its owner still reads the run");
    assert_eq!(still["cuts"], run["cuts"]);
    assert_eq!(still["runs_left"], 0);
    let (status, _) = tune
        .app
        .post(&events(run_uuid), cut_charge, Some(&token))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let recorded: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tune_events")
        .fetch_one(&tune.pool)
        .await
        .unwrap();
    assert_eq!(recorded, 1, "a refused event records nothing");
}

#[sqlx::test]
async fn a_grant_that_ran_out_turns_tune_off_again(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    assert_eq!(tune.status(&token).await["enabled"], true);
    sqlx::query("UPDATE feature_grants SET expires_at = now() - INTERVAL '1 second'")
        .execute(&tune.pool)
        .await
        .unwrap();
    assert_eq!(
        tune.status(&token).await,
        json!({"enabled": false, "runs_left": 0, "paused": false})
    );
}

#[sqlx::test]
async fn open_to_everyone_an_account_gets_the_free_runs_or_its_grants_own_number(pool: PgPool) {
    let tune = Tune::open_to(
        pool,
        Limits::new(1, 50),
        ScriptedAdvisor::new(),
        Audience::Everyone,
    )
    .await;
    let (free, _) = tune.app.register_verified("free").await;
    let (plain, plain_id) = tune.app.register_verified("plain").await;
    let (paid, paid_id) = tune.app.register_verified("paid").await;
    tune.grant(&plain_id, None).await;
    tune.grant(&paid_id, Some(20)).await;

    for (who, token, runs) in [
        ("free", &free, 1),
        ("plain", &plain, 1),
        ("paid", &paid, 20),
    ] {
        assert_eq!(
            tune.status(token).await,
            json!({"enabled": true, "runs_left": runs, "paused": false}),
            "{who}"
        );
    }

    // The daily check counts against the same number the status shows.
    let hands = [&[CHARGE][..], &[CHARGE, STONE]];
    for (who, token, second) in [("free", &free, None), ("paid", &paid, Some(18))] {
        let mut decks = Vec::new();
        for (at, hand) in hands.iter().enumerate() {
            decks.push(tune.deck(token, &format!("{who} {at}"), hand).await);
        }
        tune.script(&[charge()], &[CHARGE]);
        let (_, run) = tune.finished(token, decks[0]).await;
        assert_eq!(run["state"], "done", "{who}: {run}");
        match second {
            None => {
                let (_, body) = tune.cuts(token, decks[1]).await;
                assert_eq!(body, json!({"outcome": "no_runs_left"}), "{who}");
            }
            Some(left) => {
                tune.script(&[charge()], &[CHARGE]);
                let (_, run) = tune.finished(token, decks[1]).await;
                assert_eq!(run["state"], "done", "{who}: {run}");
                assert_eq!(run["runs_left"], left, "{who}: {run}");
            }
        }
    }
}

#[sqlx::test]
async fn open_to_granted_accounts_a_grant_carries_its_own_daily_runs(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (ungranted, _) = tune.app.register_verified("ungranted").await;
    let (plain, _) = tune.tuner("plain").await;
    let (paid, paid_id) = tune.app.register_verified("paid").await;
    tune.grant(&paid_id, Some(20)).await;

    assert_eq!(
        tune.status(&ungranted).await,
        json!({"enabled": false, "runs_left": 0, "paused": false})
    );
    assert_eq!(
        tune.status(&plain).await,
        json!({"enabled": true, "runs_left": 3, "paused": false}),
        "a grant with no number gets the free runs"
    );
    assert_eq!(
        tune.status(&paid).await,
        json!({"enabled": true, "runs_left": 20, "paused": false})
    );
}

#[sqlx::test]
async fn the_monthly_cap_pauses_a_granted_account_too(pool: PgPool) {
    let tune = Tune::new(pool, Limits::new(3, 0)).await;
    let (paid, paid_id) = tune.app.register_verified("paid").await;
    tune.grant(&paid_id, Some(20)).await;
    let deck_id = tune.deck(&paid, "Two Heavens", &[CHARGE]).await;
    assert_eq!(
        tune.status(&paid).await,
        json!({"enabled": true, "runs_left": 20, "paused": true})
    );
    let (_, body) = tune.cuts(&paid, deck_id).await;
    assert_eq!(body, json!({"outcome": "paused"}));
    assert!(
        tune.advisor.requests().is_empty(),
        "a paused request called no model"
    );
}

#[sqlx::test]
async fn a_failed_run_keeps_its_cost_and_gives_the_run_back(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;
    let proposal = json!({"plan": "p", "cuts": [charge()]});
    let failed = async || {
        let (_, run) = tune.finished(&token, deck_id).await;
        assert_eq!(run["state"], "failed", "{run}");
        assert_eq!(run["cuts"], json!([]), "nothing is shown unchecked");
        assert_eq!(run["runs_left"], 3, "a failed run uses none");
        run
    };

    // The one cut's check holds no verdict, so it is dropped, and the refill is refused.
    tune.advisor.push(Scripted::Answer(proposal.clone()));
    tune.advisor
        .check(CHARGE, Scripted::Answer(json!({"verdicts": "all fine"})));
    tune.advisor
        .push_refill(Scripted::NoAnswer(NoAnswer::Refused));
    assert_eq!(failed().await["stage"], "checking");
    // The proposal is cut off before any cut, so nothing is checked.
    tune.advisor.push(Scripted::NoAnswer(NoAnswer::CutOff));
    assert_eq!(failed().await["stage"], "picking");
    // The script is empty: the service can't be reached.
    failed().await;
    assert_eq!(
        tune.runs().await,
        [
            ("failed".to_owned(), 36_000, 4_500, CALL_COST * 3),
            ("failed".to_owned(), 12_000, 1_500, CALL_COST),
            ("failed".to_owned(), 0, 0, 0),
        ],
        "a failed run costs what each of its calls used"
    );
    assert_eq!(tune.status(&token).await["runs_left"], 3);

    // A proposal with nothing worth keeping, and a refill that finds nothing either, is a
    // finished run with no cuts.
    tune.advisor
        .push(Scripted::Answer(json!({"plan": "p", "cuts": []})));
    let (_, run) = tune.finished(&token, deck_id).await;
    assert_eq!(run["state"], "done", "{run}");
    assert_eq!(run["stage"], "picking", "nothing was ever checked");
    assert_eq!(run["cuts"], json!([]));
    assert_eq!(run["runs_left"], 2);
    assert_eq!(tune.advisor.requests().len(), 7);
}

/// Asks for `deck_id`'s cuts with the script as it stands and asserts the run finished with no
/// cut, used a run, and is the deck's saved answer: asked again it is served as it is, with no
/// model called, no run used and Tune not down.
async fn finishes_with_no_cuts_and_is_served_again(tune: &Tune, token: &str, deck_id: Uuid) {
    let (run_id, run) = tune.finished(token, deck_id).await;
    assert_eq!(run.get("state"), Some(&json!("done")), "{run}");
    assert_eq!(run.get("cuts"), Some(&json!([])), "{run}");
    assert_eq!(run.get("failure"), None, "{run}");
    assert_eq!(
        run.get("runs_left"),
        Some(&json!(2)),
        "a run its calls answered uses a run"
    );
    let asked = tune.advisor.requests().len();
    let cost = tune.runs().await;
    assert_eq!(cost.len(), 1);
    assert!(
        cost.iter().all(|run| run.3 > 0),
        "its calls are paid for: {cost:?}"
    );

    for _ in 0..2 {
        let (status, again) = tune.cuts(token, deck_id).await;
        assert_eq!(status, StatusCode::OK, "{again}");
        assert_eq!(
            again,
            json!({
                "outcome": "cuts",
                "run_id": run_id,
                "cuts": [],
                "runs_left": 2,
                "fresh": false,
            })
        );
    }
    assert_eq!(
        tune.advisor.requests().len(),
        asked,
        "asking again called no model"
    );
    assert_eq!(tune.runs().await, cost, "and made no run and no cost");
    assert_eq!(
        tune.status(token).await,
        json!({"enabled": true, "runs_left": 2, "paused": false, "runs_used": 1})
    );
}

#[sqlx::test]
async fn a_checked_run_with_no_cuts_uses_a_run_and_is_served_again_at_no_cost(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;
    // The one cut fails its check and the refill names nothing more.
    tune.script(&[charge()], &[]);
    finishes_with_no_cuts_and_is_served_again(&tune, &token, deck_id).await;
}

#[sqlx::test]
async fn an_unchecked_run_with_no_cuts_uses_a_run_and_is_served_again_at_no_cost(pool: PgPool) {
    let tune = unchecked(pool, ScriptedAdvisor::new()).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;
    // Quiet Study is a real card this deck doesn't hold, so the code drops the one cut.
    tune.advisor.push(Scripted::Answer(json!({
        "plan": "Attack with many creatures.",
        "cuts": [{
            "card": 2, "name": STONE, "metrics": [],
            "reason": "Quiet Study does this job better than this card ever does in your deck.",
        }],
    })));
    finishes_with_no_cuts_and_is_served_again(&tune, &token, deck_id).await;
    assert_eq!(models(&tune), [PROPOSER], "nothing more was asked");
}

/// One step of a held run: how many steps its proposal may take and how many checks may
/// answer, then the stage, the counts (candidates, to check, checked) and the cuts it shows.
type Step<'cut> = (usize, usize, &'static str, [u64; 3], Vec<&'cut Value>);

/// Where `stage` comes in a run.
fn stage_order(stage: &Value) -> usize {
    ["reading", "picking", "checking"]
        .iter()
        .position(|name| stage == name)
        .unwrap()
}

#[sqlx::test]
async fn a_new_run_answers_before_the_model_is_asked_and_only_moves_forward(pool: PgPool) {
    let tune = Tune::held(pool).await;
    let (token, _) = tune.tuner("tuner").await;
    let (stranger, _) = tune.tuner("stranger").await;
    let deck_id = tune
        .deck(&token, "Two Heavens", &[CHARGE, STONE, SENTINEL])
        .await;
    tune.advisor.push(Scripted::Answer(json!({
        "plan": "Attack with many creatures.",
        "cuts": [charge(), stone(), cut(SENTINEL, &[])],
    })));
    tune.advisor
        .check(CHARGE, Scripted::Answer(verdict("pass")));
    tune.advisor.check(STONE, Scripted::Answer(verdict("fail")));
    tune.advisor
        .check(SENTINEL, Scripted::Answer(verdict("pass")));

    let (status, started) = tune.cuts(&token, deck_id).await;
    assert_eq!(status, StatusCode::OK, "{started}");
    let run_id = started["run_id"].as_str().unwrap().to_owned();
    assert_eq!(
        started,
        json!({"outcome": "running", "run_id": run_id, "runs_left": 2})
    );
    assert_eq!(
        tune.advisor.requests().len(),
        0,
        "the reply came before the model was asked"
    );
    let (_, again) = tune.cuts(&token, deck_id).await;
    assert_eq!(again, started, "asking again names the run already at work");
    assert_eq!(tune.runs().await.len(), 1);

    let mut readings = vec![tune.run(&token, &run_id).await];
    assert_eq!(
        readings[0],
        json!({
            "state": "running",
            "stage": "reading",
            "candidates": 0,
            "checked": 0,
            "to_check": 0,
            "started_at": readings[0]["started_at"],
            "cuts": [],
            "runs_left": 2,
        })
    );

    // Each step lets the proposal go some steps further (take its request, send a piece, end)
    // or lets some checks answer. A cut's check starts the moment the cut is complete, so the
    // first cut is shown while the proposal is still arriving.
    let charge_cut =
        json!({"scryfall_data_id": tune.id(CHARGE), "reason": REASON, "charts": ["mana_curve"]});
    let sentinel_cut =
        json!({"scryfall_data_id": tune.id(SENTINEL), "reason": REASON, "charts": []});
    let steps: [Step<'_>; 7] = [
        (1, 0, "picking", [0, 0, 0], vec![]),
        (2, 0, "picking", [1, 1, 0], vec![]),
        (0, 1, "picking", [1, 1, 1], vec![&charge_cut]),
        (1, 0, "picking", [2, 2, 1], vec![&charge_cut]),
        (1, 0, "picking", [3, 3, 1], vec![&charge_cut]),
        (2, 0, "checking", [3, 3, 1], vec![&charge_cut]),
        (
            0,
            2,
            "checking",
            [3, 3, 3],
            vec![&charge_cut, &sentinel_cut],
        ),
    ];
    let last = steps.len().saturating_sub(1);
    for (at, (through, checks, stage, [candidates, to_check, checked], cuts)) in
        steps.into_iter().enumerate()
    {
        tune.advisor.let_through(through);
        tune.advisor.let_checks_through(checks);
        let state = if at == last { "done" } else { "running" };
        let cuts = json!(cuts);
        let reading = tune
            .wait_for(&token, &run_id, |run| {
                run["state"] == state
                    && run["stage"] == stage
                    && run["candidates"] == candidates
                    && run["to_check"] == to_check
                    && run["checked"] == checked
                    && run["cuts"] == cuts
            })
            .await;
        readings.push(reading);
        if at == 0 {
            assert_eq!(tune.advisor.requests().len(), 1);
        }
        if at == 2 {
            let (status, body) = tune
                .app
                .post(
                    &tune_run_events_route(run_id.parse().unwrap()),
                    json!({"scryfall_data_id": tune.id(CHARGE), "action": "cut"}),
                    Some(&token),
                )
                .await;
            assert_eq!(
                status,
                StatusCode::NO_CONTENT,
                "a shown cut can be acted on while the proposal still arrives: {body}"
            );
        }
    }

    for pair in readings.windows(2) {
        let (before, after) = (&pair[0], &pair[1]);
        assert!(stage_order(&before["stage"]) <= stage_order(&after["stage"]));
        for count in ["candidates", "to_check", "checked"] {
            assert!(before[count].as_u64() <= after[count].as_u64(), "{count}");
        }
        let (shown, now) = (
            before["cuts"].as_array().unwrap(),
            after["cuts"].as_array().unwrap(),
        );
        assert_eq!(&now[..shown.len()], &shown[..], "a shown cut stays put");
        assert_eq!(after["started_at"], before["started_at"]);
    }
    assert_eq!(
        tune.runs().await,
        [("ok".to_owned(), 60_000, 7_500, CALL_COST * 5)],
        "the proposal, three checks and the refill"
    );

    let route = tune_run_route(run_id.parse().unwrap());
    let (status, _) = tune.app.get(&route, Some(&stranger)).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "another account's run");
    let (status, _) = tune
        .app
        .get(&tune_run_route(Uuid::new_v4()), Some(&token))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = tune.app.get(&route, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

/// A proposal for [`CHARGE`] and [`STONE`] whose stream breaks inside the second cut.
fn broken_after_charge() -> Scripted {
    // A model writes the plan first, as the schema orders it.
    Scripted::Broken(vec![
        r#"{"plan": "Attack.", "cuts": ["#.to_owned(),
        charge().to_string(),
        r#",{"card": 2, "name": "Slow St"#.to_owned(),
    ])
}

#[sqlx::test]
async fn a_proposal_that_breaks_after_a_cut_keeps_it_and_the_refill_covers_the_rest(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune
        .deck(&token, "Two Heavens", &[CHARGE, STONE, SENTINEL])
        .await;
    tune.advisor.push(broken_after_charge());
    tune.advisor.push_refill(Scripted::Answer(json!({
        "plan": "Attack.",
        "cuts": [charge(), stone(), cut(SENTINEL, &[])],
    })));
    for name in [CHARGE, STONE, SENTINEL] {
        tune.advisor.check(name, Scripted::Answer(verdict("pass")));
    }
    let (_, run) = tune.finished(&token, deck_id).await;
    assert_eq!(run["state"], "done", "{run}");
    assert_eq!(
        (&run["candidates"], &run["to_check"], &run["checked"]),
        (&json!(3), &json!(3), &json!(3)),
        "one cut before the break, two more from the refill: {run}"
    );
    let shown: Vec<&Value> = run["cuts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|cut| &cut["scryfall_data_id"])
        .collect();
    assert_eq!(
        shown[0],
        &json!(tune.id(CHARGE)),
        "the first round comes first"
    );
    assert_eq!(shown.len(), 3);
    assert_eq!(
        tune.checked(),
        [CHARGE, SENTINEL, STONE],
        "the card already checked is not checked again"
    );
    let requests = tune.advisor.requests();
    let refill = requests
        .iter()
        .find(|request| request.user.contains("already been looked at"))
        .unwrap();
    assert!(
        refill.user.contains(&format!(
            "do not name any of them again: {CHARGE}. Name the next 7 cards"
        )),
        "{}",
        refill.user
    );
    assert_eq!(
        tune.runs().await,
        [("ok".to_owned(), 60_000, 7_500, CALL_COST * 5)],
        "the broken proposal, the refill and three checks"
    );
    let plan: String = sqlx::query_scalar("SELECT answer ->> 'plan' FROM tune_runs")
        .fetch_one(&tune.pool)
        .await
        .unwrap();
    assert_eq!(plan, "Attack.", "the plan arrived whole before the break");
}

#[sqlx::test]
async fn a_run_whose_refill_fails_is_failed_and_keeps_the_cuts_that_passed(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;
    tune.advisor.push(broken_after_charge());
    tune.advisor
        .check(CHARGE, Scripted::Answer(verdict("pass")));
    tune.advisor
        .push_refill(Scripted::NoAnswer(NoAnswer::Refused));
    let (run_id, run) = tune.finished(&token, deck_id).await;
    assert_eq!(
        run,
        json!({
            "state": "failed",
            "stage": "checking",
            "candidates": 1,
            "checked": 1,
            "to_check": 1,
            "started_at": run["started_at"],
            "cuts": [
                {"scryfall_data_id": tune.id(CHARGE), "reason": REASON, "charts": ["mana_curve"]},
            ],
            "runs_left": 3,
        }),
        "the cut that passed before the failure stays, and the day's run is given back"
    );
    assert_eq!(
        tune.runs().await,
        [("failed".to_owned(), 36_000, 4_500, CALL_COST * 3)],
        "the broken proposal, the check and the refused refill"
    );
    let (status, body) = tune
        .app
        .post(
            &tune_run_events_route(run_id.parse().unwrap()),
            json!({"scryfall_data_id": tune.id(CHARGE), "action": "keep"}),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");

    tune.script(&[charge()], &[CHARGE]);
    let (again_id, again) = tune.finished(&token, deck_id).await;
    assert_ne!(
        again_id, run_id,
        "a failed run is never served as the saved answer"
    );
    assert_eq!(again["state"], "done", "{again}");
}

#[sqlx::test]
async fn two_reservations_for_one_deck_at_once_start_one_run(pool: PgPool) {
    let tune = Tune::held(pool).await;
    let (token, user_id) = tune.tuner("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE]).await;
    let repo = Postgres::from_pool(tune.pool.clone());
    let key = RunKey {
        user_id: user_id.parse().unwrap(),
        deck_id,
        feature: Feature::Cuts,
        fingerprint: "f".to_owned(),
        prompt_version: "cuts-0",
        model: "m".to_owned(),
    };
    let (first, second) = (Uuid::new_v4(), Uuid::new_v4());
    let (a, b) = tokio::join!(
        repo.reserve_run(first, &key, default_limits()),
        repo.reserve_run(second, &key, default_limits()),
    );
    let mut outcomes = [a.unwrap(), b.unwrap()];
    outcomes.sort_by_key(|outcome| *outcome != Reservation::Reserved);
    let [Reservation::Reserved, Reservation::AlreadyRunning(named)] = outcomes else {
        panic!("{outcomes:?}");
    };
    assert!(named == first || named == second);
    assert_eq!(tune.runs().await.len(), 1);
    assert_eq!(tune.status(&token).await["runs_left"], 2);

    let other_deck = RunKey {
        fingerprint: "g".to_owned(),
        ..key
    };
    assert_eq!(
        repo.reserve_run(Uuid::new_v4(), &other_deck, default_limits())
            .await
            .unwrap(),
        Reservation::Reserved,
        "a deck in another state is another run"
    );
}

#[sqlx::test]
async fn a_pending_run_past_its_limit_reads_as_failed_and_gives_its_run_back(pool: PgPool) {
    let tune = Tune::held(pool).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE]).await;

    let (_, started) = tune.cuts(&token, deck_id).await;
    let run_id = started["run_id"].as_str().unwrap().to_owned();
    assert_eq!(tune.status(&token).await["runs_left"], 2);
    sqlx::query("UPDATE tune_runs SET created_at = created_at - INTERVAL '4 minutes'")
        .execute(&tune.pool)
        .await
        .unwrap();
    let run = tune.run(&token, &run_id).await;
    assert_eq!(run["state"], "running", "four minutes is within the limit");
    assert_eq!(run["runs_left"], 2);

    sqlx::query("UPDATE tune_runs SET created_at = created_at - INTERVAL '2 minutes'")
        .execute(&tune.pool)
        .await
        .unwrap();
    let run = tune.run(&token, &run_id).await;
    assert_eq!(run["state"], "failed", "its task is taken for lost: {run}");
    assert_eq!(run["runs_left"], 3);
    assert_eq!(tune.status(&token).await["runs_left"], 3);

    let (_, again) = tune.cuts(&token, deck_id).await;
    assert_eq!(again["outcome"], "running", "{again}");
    assert_ne!(
        again["run_id"],
        json!(run_id),
        "a lost run is not named again"
    );
    assert_eq!(again["runs_left"], 2);
}

#[sqlx::test]
async fn a_server_that_starts_fails_the_runs_left_at_work_and_gives_them_back(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let done = tune.deck(&token, "Done", &[CHARGE, STONE]).await;
    tune.script(&[charge()], &[CHARGE]);
    tune.finished(&token, done).await;

    // The run at work belongs to a server that is gone by the time the next one starts.
    let hangs = || Scripted::Hangs(HUNG, Vec::new());
    tune.advisor.push(hangs());
    let lost = tune.deck(&token, "Lost", &[CHARGE]).await;
    let (_, started) = tune.cuts(&token, lost).await;
    let run_id = started["run_id"].as_str().unwrap().to_owned();
    assert_eq!(tune.run(&token, &run_id).await["state"], "running");
    assert_eq!(tune.status(&token).await["runs_left"], 1);

    let starting = Postgres::from_pool(tune.pool.clone());
    assert_eq!(starting.fail_pending_runs().await.unwrap(), 1);
    let run = tune.run(&token, &run_id).await;
    assert_eq!(run["state"], "failed", "{run}");
    assert_eq!(run["runs_left"], 2, "the run is given back: {run}");
    let states: Vec<String> = tune.runs().await.into_iter().map(|run| run.0).collect();
    assert_eq!(states, ["ok", "failed"], "a finished run stays finished");
    tune.advisor.push(hangs());
    let (_, again) = tune.cuts(&token, lost).await;
    assert_ne!(
        again["run_id"],
        json!(run_id),
        "the lost run is not named again"
    );
    assert_eq!(starting.fail_pending_runs().await.unwrap(), 1);
    assert_eq!(starting.fail_pending_runs().await.unwrap(), 0);
}

/// Waits until `done` says so, for work the run does on its own task.
async fn until(what: &str, mut done: impl AsyncFnMut() -> bool) {
    let start = std::time::Instant::now();
    while !done().await {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "never happened: {what}"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// Moves the clock `by` on, for the calls waiting on it.
async fn pass_time(by: Duration) {
    tokio::time::pause();
    tokio::time::advance(by).await;
    tokio::time::resume();
}

/// What a call that hangs has reported: a proposal's reading, and some of its writing.
const HUNG: models::TokenUsage = models::TokenUsage {
    tokens_in: 12_000,
    tokens_out: 800,
};

#[sqlx::test]
async fn a_call_dropped_at_its_time_limit_costs_what_it_had_reported(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;

    // The proposal hangs before a cut, so the run fails with nothing else asked.
    tune.advisor.push(Scripted::Hangs(HUNG, Vec::new()));
    let (_, started) = tune.cuts(&token, deck_id).await;
    let run_id = started["run_id"].as_str().unwrap().to_owned();
    until("the proposal is out", async || {
        tune.run(&token, &run_id).await["stage"] == "picking"
    })
    .await;
    pass_time(models::CALL_LIMIT).await;
    until("the run ends", async || {
        tune.run(&token, &run_id).await["state"] == "failed"
    })
    .await;
    assert_eq!(
        tune.runs().await,
        [(
            "failed".to_owned(),
            12_000,
            800,
            cost_micro_usd(WORKSHOP_TEST_MODEL, HUNG)
        )]
    );
    assert_eq!(tune.status(&token).await["runs_left"], 3);
}

#[sqlx::test]
async fn a_run_stopped_at_its_own_limit_costs_what_its_open_calls_had_reported(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune
        .deck(&token, "Two Heavens", &[CHARGE, STONE, SENTINEL])
        .await;
    tune.advisor.push(Scripted::Answer(
        json!({"plan": "p", "cuts": [charge(), stone()]}),
    ));
    for name in [CHARGE, STONE] {
        tune.advisor.check(name, Scripted::Hangs(HUNG, Vec::new()));
    }
    let (_, started) = tune.cuts(&token, deck_id).await;
    let run_id = started["run_id"].as_str().unwrap().to_owned();
    // The run is checking once its proposal has ended.
    until("both checks are out", async || {
        tune.run(&token, &run_id).await["stage"] == "checking" && tune.checked().len() == 2
    })
    .await;
    let hung = cost_micro_usd(WORKSHOP_TEST_MODEL, HUNG);
    pass_time(models::RUN_LIMIT).await;
    until("the run ends", async || tune.runs().await[0].0 == "failed").await;
    assert_eq!(
        tune.runs().await,
        [(
            "failed".to_owned(),
            36_000,
            1_500 + 1_600,
            [CALL_COST, hung, hung].iter().sum()
        )],
        "the finished proposal at its own count, each check at what it reported"
    );
}

#[sqlx::test]
async fn events_are_recorded_for_the_owners_own_cuts_only(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let (stranger, _) = tune.tuner("stranger").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;
    tune.script(&[charge()], &[CHARGE]);
    let (run_id, _) = tune.finished(&token, deck_id).await;
    let run_id: Uuid = run_id.parse().unwrap();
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

#[sqlx::test]
async fn a_deck_under_ten_cards_has_no_cuts_and_uses_no_run(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let mut nine: Vec<&str> = FILLERS.iter().copied().take(7).collect();
    nine.extend([CHARGE, STONE]);
    let deck_id = tune.small_deck(&token, "Nine Cards", &nine).await;

    let (status, body) = tune.cuts(&token, deck_id).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body,
        json!({
            "outcome": "cuts",
            "run_id": Uuid::nil(),
            "cuts": [],
            "runs_left": 3,
            "fresh": false,
        })
    );
    assert!(tune.advisor.requests().is_empty(), "no model was asked");
    assert!(tune.runs().await.is_empty(), "no run was stored");
    assert_eq!(tune.status(&token).await["runs_left"], 3);

    // The tenth card makes it a deck Cuts runs on.
    tune.add(&token, deck_id, SENTINEL).await;
    tune.script(&[charge()], &[CHARGE]);
    let (_, run) = tune.finished(&token, deck_id).await;
    assert_eq!(run["state"], "done", "{run}");
    assert_eq!(tune.runs().await.len(), 1);
}

/// The saved answer for a deck holding Charge, Stone and Sentinel that proposed Charge and
/// Stone, with the deck and the run's id.
async fn saved_cuts_of_charge_and_stone(tune: &Tune, token: &str) -> (Uuid, String, Value) {
    let deck_id = tune
        .deck(token, "Two Heavens", &[CHARGE, STONE, SENTINEL])
        .await;
    tune.script(&[charge(), stone()], &[CHARGE, STONE]);
    let (run_id, run) = tune.finished(token, deck_id).await;
    let cuts = run.get("cuts").cloned().unwrap();
    assert_eq!(cuts.as_array().map(Vec::len), Some(2), "{run}");
    (deck_id, run_id, cuts)
}

#[sqlx::test]
async fn a_deck_short_only_its_runs_own_cuts_is_served_that_run(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let (deck_id, run_id, cuts) = saved_cuts_of_charge_and_stone(&tune, &token).await;
    let saved = json!({
        "outcome": "cuts",
        "run_id": run_id,
        "cuts": cuts,
        "runs_left": 2,
        "fresh": false,
    });

    tune.remove(&token, deck_id, CHARGE).await;
    let (_, one_gone) = tune.cuts(&token, deck_id).await;
    assert_eq!(one_gone, saved, "one proposed cut gone");

    tune.remove(&token, deck_id, STONE).await;
    let (_, all_gone) = tune.cuts(&token, deck_id).await;
    assert_eq!(all_gone, saved, "every proposed cut gone");

    tune.add(&token, deck_id, CHARGE).await;
    let (_, one_back) = tune.cuts(&token, deck_id).await;
    assert_eq!(one_back, saved, "one of them put back");

    assert_eq!(tune.advisor.requests().len(), 4, "no model was asked again");
    assert_eq!(tune.runs().await.len(), 1, "no run was stored");
    assert_eq!(tune.status(&token).await["runs_left"], 2);
}

#[sqlx::test]
async fn a_proposed_cut_moved_off_the_main_board_is_served_that_run(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let (deck_id, run_id, cuts) = saved_cuts_of_charge_and_stone(&tune, &token).await;
    let saved = json!({
        "outcome": "cuts",
        "run_id": run_id,
        "cuts": cuts,
        "runs_left": 2,
        "fresh": false,
    });

    tune.move_to(&token, deck_id, CHARGE, "maybeboard").await;
    let (_, on_maybe) = tune.cuts(&token, deck_id).await;
    assert_eq!(on_maybe, saved, "one proposed cut on the maybeboard");

    tune.move_to(&token, deck_id, STONE, "sideboard").await;
    let (_, both_off) = tune.cuts(&token, deck_id).await;
    assert_eq!(both_off, saved, "every proposed cut off the main board");

    tune.move_to(&token, deck_id, CHARGE, "deck").await;
    let (_, one_back) = tune.cuts(&token, deck_id).await;
    assert_eq!(one_back, saved, "one of them moved back");

    assert_eq!(tune.advisor.requests().len(), 4, "no model was asked again");
    assert_eq!(tune.runs().await.len(), 1, "no run was stored");
    assert_eq!(tune.status(&token).await["runs_left"], 2);
}

#[sqlx::test]
async fn a_deck_short_a_card_its_run_did_not_propose_is_a_new_run(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let (deck_id, run_id, _) = saved_cuts_of_charge_and_stone(&tune, &token).await;

    // A proposed cut gone as well doesn't excuse the card the run never named.
    tune.remove(&token, deck_id, CHARGE).await;
    tune.remove(&token, deck_id, SENTINEL).await;
    tune.script(&[stone()], &[STONE]);
    let (_, changed) = tune.cuts(&token, deck_id).await;
    assert_eq!(changed["outcome"], "running", "{changed}");
    assert_ne!(changed["run_id"], json!(run_id));
    assert_eq!(changed["runs_left"], 1);
}

#[sqlx::test]
async fn a_deck_with_a_card_added_since_its_run_is_a_new_run(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let (deck_id, run_id, _) = saved_cuts_of_charge_and_stone(&tune, &token).await;

    tune.remove(&token, deck_id, CHARGE).await;
    tune.add(&token, deck_id, STUDY).await;
    tune.script(&[stone()], &[STONE]);
    let (_, changed) = tune.cuts(&token, deck_id).await;
    assert_eq!(changed["outcome"], "running", "{changed}");
    assert_ne!(changed["run_id"], json!(run_id));
    assert_eq!(changed["runs_left"], 1);
}

/// The saved answer for a deck holding three copies of Charge, two of Stone and three of
/// Sentinel that proposed Charge and Stone, as [`saved_cuts_of_charge_and_stone`] gives it.
async fn saved_cuts_from_a_deck_with_copies(tune: &Tune, token: &str) -> (Uuid, Value) {
    let deck_id = tune
        .deck(token, "Two Heavens", &[CHARGE, STONE, SENTINEL])
        .await;
    tune.hold(deck_id, CHARGE, 3).await;
    tune.hold(deck_id, STONE, 2).await;
    tune.hold(deck_id, SENTINEL, 3).await;
    tune.script(&[charge(), stone()], &[CHARGE, STONE]);
    let (run_id, run) = tune.finished(token, deck_id).await;
    let cuts = run.get("cuts").cloned().unwrap();
    assert_eq!(cuts.as_array().map(Vec::len), Some(2), "{run}");
    let saved = json!({
        "outcome": "cuts",
        "run_id": run_id,
        "cuts": cuts,
        "runs_left": 2,
        "fresh": false,
    });
    (deck_id, saved)
}

#[sqlx::test]
async fn a_deck_with_one_copy_less_of_its_runs_cuts_is_served_that_run(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let (deck_id, saved) = saved_cuts_from_a_deck_with_copies(&tune, &token).await;

    tune.hold(deck_id, CHARGE, 2).await;
    let (_, one_less) = tune.cuts(&token, deck_id).await;
    assert_eq!(one_less, saved, "one of three copies cut");

    tune.hold(deck_id, STONE, 1).await;
    let (_, two_less) = tune.cuts(&token, deck_id).await;
    assert_eq!(two_less, saved, "two cards at one copy less");

    tune.hold(deck_id, CHARGE, 3).await;
    let (_, undone) = tune.cuts(&token, deck_id).await;
    assert_eq!(undone, saved, "the first cut undone");

    assert_eq!(tune.runs().await.len(), 1, "no run was stored");
    assert_eq!(tune.status(&token).await["runs_left"], 2);
}

#[sqlx::test]
async fn a_copy_cut_and_a_last_copy_cut_are_served_that_run(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune
        .deck(&token, "Two Heavens", &[CHARGE, STONE, SENTINEL])
        .await;
    tune.hold(deck_id, CHARGE, 3).await;
    tune.script(&[charge(), stone()], &[CHARGE, STONE]);
    let (run_id, _) = tune.finished(&token, deck_id).await;

    tune.hold(deck_id, CHARGE, 2).await;
    tune.remove(&token, deck_id, STONE).await;
    let (_, again) = tune.cuts(&token, deck_id).await;
    assert_eq!(again["outcome"], "cuts", "{again}");
    assert_eq!(again["run_id"], json!(run_id));
    assert_eq!(again["runs_left"], 2);
    assert_eq!(tune.runs().await.len(), 1, "no run was stored");
}

#[sqlx::test]
async fn a_deck_whose_copies_changed_any_other_way_is_a_new_run(pool: PgPool) {
    // Each change starts from a run of its own, in an account of its own.
    let tune = Tune::new(pool, default_limits()).await;
    for (player, changes, why) in [
        ("unnamed", vec![(SENTINEL, 2)], "a card the run never named"),
        (
            "both",
            vec![(CHARGE, 2), (SENTINEL, 2)],
            "a card the run never named, beside one it cut",
        ),
        ("twice", vec![(CHARGE, 1)], "two copies less of one cut"),
        ("more", vec![(CHARGE, 4)], "a copy more of a cut"),
    ] {
        let (token, _) = tune.tuner(player).await;
        let (deck_id, saved) = saved_cuts_from_a_deck_with_copies(&tune, &token).await;
        for (name, copies) in changes {
            tune.hold(deck_id, name, copies).await;
        }
        tune.script(&[stone()], &[STONE]);
        let (_, run) = tune.finished(&token, deck_id).await;
        assert_eq!(run["state"], "done", "{why}: {run}");
        let (_, changed) = tune.cuts(&token, deck_id).await;
        assert_ne!(changed["run_id"], saved["run_id"], "{why}");
        assert_eq!(changed["runs_left"], 1, "{why}");
    }
}

#[sqlx::test]
async fn a_run_still_checking_is_named_again_once_its_first_cut_is_gone(pool: PgPool) {
    let tune = Tune::held(pool).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune
        .deck(&token, "Two Heavens", &[CHARGE, STONE, SENTINEL])
        .await;
    tune.script(&[charge(), stone()], &[CHARGE, STONE]);
    let (_, started) = tune.cuts(&token, deck_id).await;
    let run_id = started["run_id"].as_str().unwrap().to_owned();
    // One step of the proposal at a time until the first cut's check has passed it.
    tune.advisor.let_checks_through(1);
    let started_at = std::time::Instant::now();
    let shown = loop {
        tune.advisor.let_through(1);
        tokio::time::sleep(Duration::from_millis(20)).await;
        let run = tune.run(&token, &run_id).await;
        if run["cuts"].as_array().is_some_and(|cuts| !cuts.is_empty()) {
            break run;
        }
        assert!(started_at.elapsed() < PATIENCE, "no cut ever showed: {run}");
    };
    assert_eq!(shown["state"], "running", "{shown}");
    assert_eq!(shown["cuts"][0]["scryfall_data_id"], json!(tune.id(CHARGE)));

    tune.remove(&token, deck_id, CHARGE).await;
    let (_, again) = tune.cuts(&token, deck_id).await;
    assert_eq!(
        again,
        json!({"outcome": "running", "run_id": run_id, "runs_left": 2})
    );
    assert_eq!(tune.runs().await.len(), 1);
}

/// The model that proposes where a test tells it apart from the one that checks.
const PROPOSER: &str = "claude-sonnet-5-6";

/// What one scripted call costs at [`PROPOSER`]'s price, in millionths of a US dollar.
const PROPOSER_CALL_COST: i64 = 39_000;

/// A Tune where [`PROPOSER`] proposes and no cut gets a check of its own, with the test model
/// as the one a refused run falls back to.
async fn unchecked(pool: PgPool, advisor: ScriptedAdvisor) -> Tune {
    let checking = Checking {
        each_cut: false,
        model: WORKSHOP_TEST_MODEL.to_owned(),
    };
    let models = (PROPOSER, checking);
    Tune::with_models(pool, default_limits(), advisor, Audience::Granted, models).await
}

/// Each request's model, oldest first.
fn models(tune: &Tune) -> Vec<String> {
    tune.advisor
        .requests()
        .into_iter()
        .map(|request| request.model)
        .collect()
}

/// The notes stored with the newest run's answer, but for the ones on a card number put right,
/// which every scripted cut gets.
async fn notes(tune: &Tune) -> Vec<String> {
    let notes: sqlx::types::Json<Vec<String>> = sqlx::query_scalar(
        "SELECT answer -> 'notes' FROM tune_runs ORDER BY created_at DESC LIMIT 1",
    )
    .fetch_one(&tune.pool)
    .await
    .unwrap();
    let mut notes = notes.0;
    notes.retain(|note| !note.starts_with("fixed: "));
    notes
}

#[sqlx::test]
async fn with_no_check_a_cut_the_code_keeps_is_shown_as_it_arrives_and_nothing_more_is_asked(
    pool: PgPool,
) {
    let tune = unchecked(pool, ScriptedAdvisor::held()).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune
        .deck(&token, "Two Heavens", &[CHARGE, STONE, SENTINEL])
        .await;
    // Quiet Study is a real card this deck doesn't hold, so a reason can't lean on it.
    let leans_on_a_stranger = json!({
        "card": 2, "name": STONE, "metrics": [],
        "reason": "Quiet Study does this job better than this card ever does in your deck.",
    });
    tune.advisor.push(Scripted::Answer(json!({
        "plan": "Attack with many creatures.",
        "cuts": [charge(), leans_on_a_stranger, cut(SENTINEL, &[])],
    })));

    let (_, started) = tune.cuts(&token, deck_id).await;
    let run_id = started["run_id"].as_str().unwrap().to_owned();
    // The request is taken, then the answer's head and its first cut arrive.
    tune.advisor.let_through(3);
    let first = tune
        .wait_for(&token, &run_id, |run| run["cuts"] != json!([]))
        .await;
    let charge_cut =
        json!({"scryfall_data_id": tune.id(CHARGE), "reason": REASON, "charts": ["mana_curve"]});
    assert_eq!(
        (&first["state"], &first["stage"], &first["cuts"]),
        (&json!("running"), &json!("picking"), &json!([charge_cut])),
        "the first cut is shown while the proposal still arrives: {first}"
    );
    assert_eq!(
        (&first["candidates"], &first["to_check"], &first["checked"]),
        (&json!(1), &json!(0), &json!(0)),
        "{first}"
    );

    tune.advisor.let_through(4);
    let run = tune
        .wait_for(&token, &run_id, |run| run["state"] != "running")
        .await;
    assert_eq!(
        run,
        json!({
            "state": "done",
            "stage": "picking",
            "candidates": 3,
            "checked": 0,
            "to_check": 0,
            "started_at": run["started_at"],
            "cuts": [
                charge_cut,
                {"scryfall_data_id": tune.id(SENTINEL), "reason": REASON, "charts": []},
            ],
            "runs_left": 2,
        })
    );
    let notes = notes(&tune).await;
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(
        notes[0].starts_with(&format!("code check dropped: {STONE} (absent): ")),
        "{notes:?}"
    );

    let requests = tune.advisor.requests();
    assert_eq!(requests.len(), 1, "no check and no refill");
    assert_eq!(requests[0].model, PROPOSER);
    assert_eq!(
        (requests[0].effort, requests[0].thinking),
        (Effort::Low, Thinking::Unset)
    );
    assert_eq!(
        tune.runs().await,
        [("ok".to_owned(), 12_000, 1_500, PROPOSER_CALL_COST)],
        "one call at the proposing model's price"
    );
}

#[sqlx::test]
async fn a_proposal_that_breaks_its_schema_is_asked_again_once(pool: PgPool) {
    let tune = unchecked(pool, ScriptedAdvisor::new()).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;

    tune.advisor
        .push(Scripted::NoAnswer(NoAnswer::SchemaMismatch));
    tune.advisor
        .push(Scripted::Answer(json!({"plan": "p", "cuts": [charge()]})));
    let (_, run) = tune.finished(&token, deck_id).await;
    assert_eq!(run["state"], "done", "{run}");
    assert_eq!(run["cuts"].as_array().unwrap().len(), 1, "{run}");
    assert_eq!(models(&tune), [PROPOSER, PROPOSER]);

    // A second broken answer is not asked about a third time.
    let other = tune
        .deck(&token, "Other Heavens", &[CHARGE, SENTINEL])
        .await;
    for _ in 0..2 {
        tune.advisor
            .push(Scripted::NoAnswer(NoAnswer::SchemaMismatch));
    }
    let (_, run) = tune.finished(&token, other).await;
    assert_eq!(run["state"], "failed", "{run}");
    assert_eq!(tune.advisor.requests().len(), 4);
    assert_eq!(
        tune.runs().await,
        [
            ("ok".to_owned(), 24_000, 3_000, PROPOSER_CALL_COST * 2),
            ("failed".to_owned(), 24_000, 3_000, PROPOSER_CALL_COST * 2),
        ],
        "the answer thrown away is paid for"
    );
}

#[sqlx::test]
async fn a_refused_proposal_falls_back_to_the_checking_model_and_its_checks(pool: PgPool) {
    let tune = unchecked(pool, ScriptedAdvisor::new()).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune
        .deck(&token, "Two Heavens", &[CHARGE, STONE, SENTINEL])
        .await;
    tune.advisor.push(Scripted::NoAnswer(NoAnswer::Refused));
    tune.script(&[charge(), stone()], &[CHARGE]);
    let (_, run) = tune.finished(&token, deck_id).await;
    assert_eq!(run["state"], "done", "{run}");
    assert_eq!(
        (&run["stage"], &run["to_check"], &run["checked"]),
        (&json!("checking"), &json!(2), &json!(2)),
        "{run}"
    );
    assert_eq!(
        run["cuts"],
        json!([{"scryfall_data_id": tune.id(CHARGE), "reason": REASON, "charts": ["mana_curve"]}]),
        "the cut whose check failed is not shown"
    );
    assert_eq!(tune.checked(), [CHARGE, STONE]);
    assert_eq!(
        models(&tune),
        [
            PROPOSER,
            WORKSHOP_TEST_MODEL,
            WORKSHOP_TEST_MODEL,
            WORKSHOP_TEST_MODEL,
            WORKSHOP_TEST_MODEL
        ],
        "the refusal, then a proposal, two checks and a refill"
    );
    assert_eq!(
        tune.runs().await,
        [(
            "ok".to_owned(),
            60_000,
            7_500,
            PROPOSER_CALL_COST + CALL_COST * 4
        )],
        "each call at its own model's price"
    );
    assert!(
        notes(&tune)
            .await
            .iter()
            .any(|note| note.contains("refused")),
        "the run says it fell back"
    );
}

#[sqlx::test]
async fn a_refusal_with_no_other_model_to_ask_fails_the_run(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;
    tune.advisor.push(Scripted::NoAnswer(NoAnswer::Refused));
    let (_, run) = tune.finished(&token, deck_id).await;
    assert_eq!(run["state"], "failed", "{run}");
    assert_eq!(tune.advisor.requests().len(), 1);
    assert_eq!(
        tune.runs().await,
        [("failed".to_owned(), 12_000, 1_500, CALL_COST)]
    );
}

/// Gives the commander play data: every filler in nine decks of ten, [`CHARGE`], [`STONE`] and
/// [`SENTINEL`] in about a quarter, and nothing on [`STUDY`].
async fn seed_play_data(tune: &Tune) {
    let played = |name: &str, decks: u32| json!({"name": name, "synergy": 0.0, "num_decks": decks, "potential_decks": 1_000});
    let mut cards: Vec<Value> = FILLERS.iter().map(|name| played(name, 900)).collect();
    cards.extend([
        played(CHARGE, 250),
        played(STONE, 300),
        played(SENTINEL, 220),
    ]);
    let (_, _, oracle_id) = tune.cards.iter().find(|card| card.0 == COMMANDER).unwrap();
    sqlx::query(
        "INSERT INTO commander_synergy (oracle_id, commander_name, payload) VALUES ($1, $2, $3)",
    )
    .bind(oracle_id)
    .bind(COMMANDER)
    .bind(sqlx::types::Json(
        json!({"lists": [{"tag": "topcards", "cards": cards}]}),
    ))
    .execute(&tune.pool)
    .await
    .unwrap();
}

fn quoting(name: &str, quote: &str) -> Value {
    json!({"card": 1, "name": name, "card_text": quote, "reason": REASON, "metrics": []})
}

/// The names of the cards listed in full between `open` and its closing tag in `prompt`.
fn listed<'prompt>(prompt: &'prompt str, tag: &str) -> Vec<&'prompt str> {
    let (_, rest) = prompt.split_once(&format!("<{tag}>\n")).unwrap();
    let (block, _) = rest.split_once(&format!("</{tag}>")).unwrap();
    block
        .lines()
        .filter_map(|line| line.strip_prefix('#'))
        .filter_map(|line| line.split_once(" | "))
        .filter_map(|(numbered, _)| numbered.split_once(' '))
        .map(|(_, name)| name)
        .collect()
}

#[sqlx::test]
async fn a_commander_with_play_data_is_asked_about_a_shortlist_and_each_cut_quotes_its_card(
    pool: PgPool,
) {
    let tune = unchecked(pool, ScriptedAdvisor::new()).await;
    seed_play_data(&tune).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune
        .deck(&token, "Two Heavens", &[CHARGE, STONE, SENTINEL, STUDY])
        .await;
    tune.advisor.push(Scripted::Answer(json!({
        "plan": "Attack with many creatures.",
        "cuts": [
            quoting(CHARGE, "Creatures you control get +2/+0"),
            quoting(STONE, "Draw two cards"),
            quoting(FILLERS[0], "This does nothing"),
            quoting(STUDY, "draw two cards, then discard a card."),
        ],
    })));
    let (_, run) = tune.finished(&token, deck_id).await;
    assert_eq!(run["state"], "done", "{run}");
    let shown: Vec<&Value> = run["cuts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|cut| &cut["scryfall_data_id"])
        .collect();
    assert_eq!(
        shown,
        [&json!(tune.id(CHARGE)), &json!(tune.id(STUDY))],
        "{run}"
    );
    assert_eq!(
        notes(&tune).await,
        [
            format!("quote dropped: {STONE}: \"Draw two cards\" is not in its text"),
            format!("dropped: {} is not a candidate", FILLERS[0]),
        ]
    );

    let requests = tune.advisor.requests();
    assert_eq!(requests.len(), 1);
    let asked = &requests[0];
    let mut candidates = listed(&asked.user, "candidates");
    candidates.sort_unstable();
    assert_eq!(
        candidates,
        [CHARGE, SENTINEL, STUDY, STONE],
        "the cards few of the commander's decks play, and the one nothing is known of: {}",
        asked.user
    );
    assert!(asked.user.contains("<rest_of_deck>\n"), "{}", asked.user);
    assert!(
        !asked.user.contains("% of decks"),
        "a shortlist shows no play rate: {}",
        asked.user
    );
    assert!(
        asked.schema["properties"]["cuts"]["items"]["required"]
            .as_array()
            .unwrap()
            .contains(&json!("card_text")),
        "{}",
        asked.schema
    );
    assert!(asked.system.contains("card_text"), "{}", asked.system);
}

#[sqlx::test]
async fn a_shortlists_refill_reads_a_longer_list_without_the_cards_already_tried(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    seed_play_data(&tune).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune
        .deck(&token, "Two Heavens", &[CHARGE, STONE, SENTINEL, STUDY])
        .await;
    tune.script(
        &[quoting(CHARGE, "Creatures you control get +2/+0")],
        &[CHARGE, SENTINEL],
    );
    tune.advisor.push_refill(Scripted::Answer(json!({
        "plan": "Attack.",
        "cuts": [
            quoting(CHARGE, "Creatures you control get +2/+0"),
            quoting(SENTINEL, "can't attack unless you control no other creatures"),
        ],
    })));
    let (_, run) = tune.finished(&token, deck_id).await;
    assert_eq!(run["state"], "done", "{run}");
    assert_eq!(run["cuts"].as_array().unwrap().len(), 2, "{run}");
    assert_eq!(
        tune.checked(),
        [CHARGE, SENTINEL],
        "the tried card is not checked again"
    );

    let requests = tune.advisor.requests();
    let check = requests
        .iter()
        .find(|request| checked_card(&request.user).is_some())
        .unwrap();
    assert!(
        !check.user.contains("% of decks"),
        "a shortlist's check shows no play rate: {}",
        check.user
    );
    let refill = requests
        .iter()
        .find(|request| request.user.contains("already been looked at"))
        .unwrap();
    assert_eq!(
        (refill.effort, refill.thinking),
        (Effort::Low, Thinking::Off),
        "a shortlist's refill is asked with no thinking"
    );
    let mut open = listed(&refill.user, "candidates");
    open.sort_unstable();
    assert_eq!(open, [SENTINEL, STUDY, STONE], "{}", refill.user);
    assert!(
        refill.user.contains(&format!(
            "do not name any of them again: {CHARGE}. Name the next 7 candidates"
        )),
        "{}",
        refill.user
    );
}

/// The newest run's stored word on how its deck was put to the model.
async fn stored_read(tune: &Tune) -> Option<String> {
    sqlx::query_scalar("SELECT answer ->> 'read' FROM tune_runs ORDER BY created_at DESC LIMIT 1")
        .fetch_one(&tune.pool)
        .await
        .unwrap()
}

/// How many emails went to the operator so far.
fn operator_mails(tune: &Tune) -> usize {
    let sent = tune.app.emails.sent.lock().unwrap();
    sent.iter()
        .filter(|email| email.to == WORKSHOP_TEST_OPERATOR)
        .count()
}

#[sqlx::test]
async fn a_provider_refusal_fails_the_run_as_down_uses_no_run_and_holds_tune_down(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;

    tune.advisor.push(Scripted::Refused);
    let (_, run) = tune.finished(&token, deck_id).await;
    assert_eq!(run["state"], "failed", "{run}");
    assert_eq!(run["failure"], "provider_down", "{run}");
    assert_eq!(run["runs_left"], 3, "a refused run uses none: {run}");
    assert_eq!(
        tune.runs().await,
        [("failed".to_owned(), 0, 0, 0)],
        "a refused call costs nothing, so the month's spend stays where it was"
    );
    assert_eq!(
        tune.status(&token).await,
        json!({"enabled": true, "runs_left": 3, "paused": false, "down": true}),
        "the status says Tune is down and the runs are kept"
    );
    assert_eq!(
        operator_mails(&tune),
        1,
        "the first refusal of the day is mailed"
    );
    {
        let sent = tune.app.emails.sent.lock().unwrap();
        let mail = sent.last().unwrap();
        assert!(mail.subject.contains("Tune is down"), "{}", mail.subject);
        let text = mail.text_body.clone().unwrap();
        assert!(
            text.contains("credit balance"),
            "what the provider said: {text}"
        );
    }

    // While it is down the start route refuses, stores no run and calls no model.
    let (status, body) = tune.cuts(&token, deck_id).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"outcome": "down"}));
    assert_eq!(tune.advisor.requests().len(), 1, "no call while it is down");
    assert_eq!(tune.runs().await.len(), 1, "no run while it is down");

    // After the window the next run asks the provider again. Still refused: Tune is down once
    // more, and the operator isn't mailed a second time that day.
    tokio::time::sleep(WORKSHOP_TEST_DOWN_FOR.saturating_add(Duration::from_millis(100))).await;
    assert_eq!(
        tune.status(&token).await.get("down"),
        None,
        "the window passed"
    );
    tune.advisor.push(Scripted::Refused);
    let (_, run) = tune.finished(&token, deck_id).await;
    assert_eq!(run["failure"], "provider_down", "{run}");
    assert_eq!(
        tune.advisor.requests().len(),
        2,
        "the provider was asked again"
    );
    assert_eq!(tune.status(&token).await["down"], true);
    assert_eq!(operator_mails(&tune), 1, "one mail a day");

    // The window passes and the provider answers: a run as any other.
    tokio::time::sleep(WORKSHOP_TEST_DOWN_FOR.saturating_add(Duration::from_millis(100))).await;
    tune.script(&[charge()], &[CHARGE]);
    let (_, run) = tune.finished(&token, deck_id).await;
    assert_eq!(run["state"], "done", "{run}");
    assert_eq!(run.get("failure"), None, "{run}");
    assert_eq!(
        tune.status(&token).await,
        json!({"enabled": true, "runs_left": 2, "paused": false, "runs_used": 1})
    );
}

#[sqlx::test]
async fn while_tune_is_down_a_saved_answer_is_still_served(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let saved = tune.deck(&token, "Saved", &[CHARGE]).await;
    let fresh = tune.deck(&token, "Fresh", &[CHARGE, STONE]).await;
    tune.script(&[charge()], &[CHARGE]);
    let (_, run) = tune.finished(&token, saved).await;
    assert_eq!(run["state"], "done", "{run}");

    tune.advisor.push(Scripted::Refused);
    let (_, run) = tune.finished(&token, fresh).await;
    assert_eq!(run["failure"], "provider_down", "{run}");

    let (_, body) = tune.cuts(&token, saved).await;
    assert_eq!(
        body["outcome"], "cuts",
        "a saved answer needs no provider: {body}"
    );
    let (_, body) = tune.cuts(&token, fresh).await;
    assert_eq!(body, json!({"outcome": "down"}));
}

#[sqlx::test]
async fn an_ordinary_failure_does_not_take_tune_down(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;

    // A cut-off answer, a refusal by the model itself, a timeout-like break, and a service
    // that can't be reached (the script is empty).
    let failures = [
        Some(Scripted::NoAnswer(NoAnswer::CutOff)),
        Some(Scripted::NoAnswer(NoAnswer::Refused)),
        Some(Scripted::NoAnswer(NoAnswer::TimedOut)),
        None,
    ];
    let before = operator_mails(&tune);
    for failure in failures {
        let label = format!("{failure:?}");
        if let Some(failure) = failure {
            tune.advisor.push(failure);
        }
        let (_, run) = tune.finished(&token, deck_id).await;
        assert_eq!(run["state"], "failed", "{label}: {run}");
        assert_eq!(run.get("failure"), None, "{label}: {run}");
        assert_eq!(
            tune.status(&token).await,
            json!({"enabled": true, "runs_left": 3, "paused": false}),
            "{label}"
        );
    }
    assert_eq!(
        operator_mails(&tune),
        before,
        "nothing to tell the operator"
    );
}

#[sqlx::test]
async fn want_more_is_recorded_once_a_day_and_the_status_says_so(pool: PgPool) {
    let tune = Tune::new(pool, Limits::new(1, 50)).await;
    let (token, user_id) = tune.tuner("tuner").await;
    let (other, _) = tune.app.register_verified("ungranted").await;
    let asked = async |token: &str| {
        let (status, body) = tune
            .app
            .post(TUNE_WANT_MORE_ROUTE, json!(null), Some(token))
            .await;
        assert_eq!(body, Value::Null, "no reply body");
        status
    };
    let recorded = async || -> Vec<(Uuid, String)> {
        sqlx::query_as(
            "SELECT user_id, kind FROM user_events WHERE kind = 'tune_want_more' ORDER BY id",
        )
        .fetch_all(&tune.pool)
        .await
        .unwrap()
    };

    // With a run still left there is nothing to ask for.
    assert_eq!(asked(&token).await, StatusCode::NOT_FOUND);
    assert_eq!(recorded().await, [], "a refused press records nothing");
    assert_eq!(tune.status(&token).await.get("wanted_more"), None);

    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;
    tune.script(&[charge()], &[CHARGE]);
    tune.finished(&token, deck_id).await;
    assert_eq!(tune.status(&token).await.get("wanted_more"), None);
    assert_eq!(asked(&token).await, StatusCode::NO_CONTENT);
    assert_eq!(asked(&token).await, StatusCode::NO_CONTENT, "twice is fine");
    let user_id: Uuid = user_id.parse().unwrap();
    assert_eq!(
        recorded().await,
        [(user_id, "tune_want_more".to_owned())],
        "pressing twice in a day records once"
    );
    assert_eq!(
        tune.status(&token).await,
        json!({"enabled": true, "runs_left": 0, "paused": false, "runs_used": 1, "wanted_more": true})
    );

    // Yesterday's press doesn't count for today.
    sqlx::query("UPDATE user_events SET occurred_at = occurred_at - interval '1 day' WHERE kind = 'tune_want_more'")
        .execute(&tune.pool)
        .await
        .unwrap();
    assert_eq!(tune.status(&token).await.get("wanted_more"), None);
    assert_eq!(asked(&token).await, StatusCode::NO_CONTENT);
    assert_eq!(recorded().await.len(), 2, "a new day records again");

    // An account Tune isn't open to has nothing to ask for.
    assert_eq!(asked(&other).await, StatusCode::NOT_FOUND);
    assert_eq!(recorded().await.len(), 2);
    let (status, _) = tune.app.post(TUNE_WANT_MORE_ROUTE, json!(null), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn want_more_is_not_found_with_tune_off(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, _) = app.register_verified("tuner").await;
    let (status, _) = app
        .post(TUNE_WANT_MORE_ROUTE, json!(null), Some(&token))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let asked: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM user_events WHERE kind = 'tune_want_more'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(asked, 0);
}

#[sqlx::test]
async fn a_run_stores_which_read_it_took(pool: PgPool) {
    // No play data: the whole deck is read.
    let tune = unchecked(pool, ScriptedAdvisor::new()).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;
    tune.advisor.push(Scripted::Answer(
        json!({"plan": "Attack with many creatures.", "cuts": [charge()]}),
    ));
    let (_, run) = tune.finished(&token, deck_id).await;
    assert_eq!(run["state"], "done", "{run}");
    assert_eq!(stored_read(&tune).await.as_deref(), Some("full"));

    // With play data for the commander: a shortlist.
    seed_play_data(&tune).await;
    let deck_id = tune
        .deck(
            &token,
            "Two Heavens again",
            &[CHARGE, STONE, SENTINEL, STUDY],
        )
        .await;
    tune.advisor.push(Scripted::Answer(json!({
        "plan": "Attack with many creatures.",
        "cuts": [quoting(CHARGE, "Creatures you control get +2/+0")],
    })));
    let (_, run) = tune.finished(&token, deck_id).await;
    assert_eq!(run["state"], "done", "{run}");
    assert_eq!(stored_read(&tune).await.as_deref(), Some("shortlist"));

    // A run that fails before it shows anything still says how it read the deck.
    tune.remove(&token, deck_id, STUDY).await;
    tune.advisor.push(Scripted::NoAnswer(NoAnswer::CutOff));
    let (_, run) = tune.finished(&token, deck_id).await;
    assert_eq!(run["state"], "failed", "{run}");
    assert_eq!(stored_read(&tune).await.as_deref(), Some("shortlist"));
}

/// A note as a player might write it.
const NOTE: &str = "Charge is how this deck closes a game";

/// The stored ratings, oldest rated first: card, verdict, reason, note.
async fn ratings(tune: &Tune) -> Vec<(Uuid, String, Option<String>, Option<String>)> {
    sqlx::query_as(
        "SELECT scryfall_data_id, verdict, reason, note FROM tune_ratings ORDER BY rated_at",
    )
    .fetch_all(&tune.pool)
    .await
    .unwrap()
}

#[sqlx::test]
async fn a_cut_marked_bad_in_this_deck_is_refused_and_no_reply_hands_a_reason_back(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let (_, run_id, _) = saved_cuts_of_charge_and_stone(&tune, &token).await;
    let route = tune_run_ratings_route(run_id.parse().unwrap());
    let charge_id = tune.id(CHARGE);
    let down = |reason: &str| {
        json!({
            "scryfall_data_id": charge_id,
            "verdict": "down",
            "reason": reason,
        })
    };

    let (status, body) = tune
        .app
        .post(&route, down("bad_in_deck"), Some(&token))
        .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "bad_in_deck is an add's answer: {body}"
    );
    assert_eq!(ratings(&tune).await, [], "nothing is stored");

    let (status, body) = tune
        .app
        .post(&route, down("good_in_deck"), Some(&token))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    let run = tune.run(&token, &run_id).await;
    assert_eq!(run["cuts"][0]["verdict"], "down", "{run}");
    assert!(
        !run.to_string().contains("good_in_deck"),
        "the run never hands a rating's reason back: {run}"
    );
}

#[sqlx::test]
async fn a_rating_is_stored_for_the_cut_and_a_new_one_replaces_it(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let (deck_id, run_id, _) = saved_cuts_of_charge_and_stone(&tune, &token).await;
    let route = tune_run_ratings_route(run_id.parse().unwrap());
    let charge_id = tune.id(CHARGE);

    let up = json!({"scryfall_data_id": charge_id, "verdict": "up"});
    let (status, body) = tune.app.post(&route, up, Some(&token)).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert_eq!(
        ratings(&tune).await,
        [(charge_id, "up".to_owned(), None, None)]
    );

    for reason in ["wrong_about_card", "good_in_deck", "reason_unclear"] {
        let down = json!({
            "scryfall_data_id": charge_id,
            "verdict": "down",
            "reason": reason,
            "note": NOTE,
        });
        let (status, body) = tune.app.post(&route, down, Some(&token)).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{reason}: {body}");
        assert_eq!(
            ratings(&tune).await,
            [(
                charge_id,
                "down".to_owned(),
                Some(reason.to_owned()),
                Some(NOTE.to_owned())
            )],
            "one rating a cut, the newest"
        );
    }

    let rated = |cuts: &Value| -> Vec<(String, bool)> {
        let cuts = cuts.as_array().unwrap().iter();
        cuts.map(|cut| {
            (
                cut["scryfall_data_id"].as_str().unwrap().to_owned(),
                cut.get("rated").is_some_and(|rated| rated == true),
            )
        })
        .collect()
    };
    let marked = [
        (charge_id.to_string(), true),
        (tune.id(STONE).to_string(), false),
    ];
    let run = tune.run(&token, &run_id).await;
    assert_eq!(
        rated(&run["cuts"]),
        marked,
        "the run says which cut is rated"
    );
    assert!(
        run["cuts"][1].get("rated").is_none(),
        "an unrated cut says nothing: {run}"
    );
    let (_, saved) = tune.cuts(&token, deck_id).await;
    assert_eq!(rated(&saved["cuts"]), marked, "so does the saved answer");
}

#[sqlx::test]
async fn a_rated_cut_comes_back_with_the_verdict_it_was_rated_with(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let (deck_id, run_id, _) = saved_cuts_of_charge_and_stone(&tune, &token).await;
    let route = tune_run_ratings_route(run_id.parse().unwrap());
    let (charge_id, stone_id) = (tune.id(CHARGE), tune.id(STONE));

    let verdicts = |cuts: &Value| -> Vec<(String, Option<String>)> {
        let cuts = cuts.as_array().unwrap().iter();
        cuts.map(|cut| {
            (
                cut["scryfall_data_id"].as_str().unwrap().to_owned(),
                cut.get("verdict").map(|v| v.as_str().unwrap().to_owned()),
            )
        })
        .collect()
    };
    let told = |charge: Option<&str>, stone: Option<&str>| {
        [
            (charge_id.to_string(), charge.map(str::to_owned)),
            (stone_id.to_string(), stone.map(str::to_owned)),
        ]
    };

    let run = tune.run(&token, &run_id).await;
    assert_eq!(verdicts(&run["cuts"]), told(None, None), "nothing rated");

    let up = json!({"scryfall_data_id": charge_id, "verdict": "up"});
    let (status, body) = tune.app.post(&route, up, Some(&token)).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    let run = tune.run(&token, &run_id).await;
    assert_eq!(
        verdicts(&run["cuts"]),
        told(Some("up"), None),
        "up comes back as up, and an unrated cut names no verdict"
    );

    let down = json!({
        "scryfall_data_id": stone_id,
        "verdict": "down",
        "reason": "good_in_deck",
    });
    let (status, body) = tune.app.post(&route, down, Some(&token)).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    let run = tune.run(&token, &run_id).await;
    assert_eq!(
        verdicts(&run["cuts"]),
        told(Some("up"), Some("down")),
        "down comes back as down"
    );
    assert_eq!(run["cuts"][0]["rated"], true, "{run}");
    assert_eq!(run["cuts"][1]["rated"], true, "{run}");
    let (_, saved) = tune.cuts(&token, deck_id).await;
    assert_eq!(
        verdicts(&saved["cuts"]),
        told(Some("up"), Some("down")),
        "the saved answer tells the same"
    );

    let changed = json!({"scryfall_data_id": charge_id, "verdict": "down"});
    let (status, body) = tune.app.post(&route, changed, Some(&token)).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    let run = tune.run(&token, &run_id).await;
    assert_eq!(
        verdicts(&run["cuts"]),
        told(Some("down"), Some("down")),
        "a changed rating comes back as the newer verdict"
    );
}

#[sqlx::test]
async fn a_rating_is_refused_from_anyone_but_the_runs_owner_and_for_a_card_it_did_not_cut(
    pool: PgPool,
) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let (stranger, _) = tune.tuner("stranger").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;
    tune.script(&[charge()], &[CHARGE]);
    let (run_id, _) = tune.finished(&token, deck_id).await;
    let route = tune_run_ratings_route(run_id.parse().unwrap());
    let rating =
        |name: &str, verdict: &str| json!({"scryfall_data_id": tune.id(name), "verdict": verdict});

    let refused = [
        (
            route.clone(),
            rating(CHARGE, "up"),
            Some(stranger.as_str()),
            StatusCode::NOT_FOUND,
        ),
        (
            route.clone(),
            rating(STONE, "up"),
            Some(token.as_str()),
            StatusCode::NOT_FOUND,
        ),
        (
            route.clone(),
            rating(CHARGE, "sideways"),
            Some(token.as_str()),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            route.clone(),
            json!({"scryfall_data_id": tune.id(CHARGE), "verdict": "down", "reason": "bored"}),
            Some(token.as_str()),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            route.clone(),
            rating(CHARGE, "up"),
            None,
            StatusCode::UNAUTHORIZED,
        ),
        (
            tune_run_ratings_route(Uuid::new_v4()),
            rating(CHARGE, "up"),
            Some(token.as_str()),
            StatusCode::NOT_FOUND,
        ),
    ];
    for (path, body, who, expected) in refused {
        let (status, reply) = tune.app.post(&path, body.clone(), who).await;
        assert_eq!(status, expected, "{body}: {reply}");
    }
    assert!(
        ratings(&tune).await.is_empty(),
        "a refused rating stores nothing"
    );
}

#[sqlx::test]
async fn a_note_is_cleaned_before_it_is_counted_and_one_too_long_is_refused_whole(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;
    tune.script(&[charge()], &[CHARGE]);
    let (run_id, _) = tune.finished(&token, deck_id).await;
    let route = tune_run_ratings_route(run_id.parse().unwrap());
    let charge_id = tune.id(CHARGE);
    let noted = |note: &str| {
        json!({
            "scryfall_data_id": charge_id,
            "verdict": "down",
            "reason": "good_in_deck",
            "note": note,
        })
    };
    let stored = async || ratings(&tune).await.pop().and_then(|rating| rating.3);

    let long = "x".repeat(281);
    let (status, reply) = tune.app.post(&route, noted(&long), Some(&token)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{reply}");
    assert!(
        ratings(&tune).await.is_empty(),
        "nothing of a long note is kept"
    );

    let full = "\u{e9}".repeat(280);
    let padded = format!("  \u{7}{full}\u{0}\n ");
    let (status, reply) = tune.app.post(&route, noted(&padded), Some(&token)).await;
    assert_eq!(
        status,
        StatusCode::NO_CONTENT,
        "280 characters once cleaned: {reply}"
    );
    assert_eq!(stored().await.as_deref(), Some(full.as_str()));

    let messy = "<b>Boots</b>\u{1b}[31m is\nhow\tNamor \u{0}survives\u{7f}";
    let (status, reply) = tune.app.post(&route, noted(messy), Some(&token)).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{reply}");
    assert_eq!(
        stored().await.as_deref(),
        Some("<b>Boots</b>[31m is how Namor survives"),
        "markup is kept as the plain text it is, control characters go"
    );

    let (status, reply) = tune.app.post(&route, noted(" \n\t "), Some(&token)).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{reply}");
    assert_eq!(stored().await, None, "a note of nothing is no note");
}

#[sqlx::test]
async fn a_note_is_stored_without_direction_or_zero_width_marks(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;
    tune.script(&[charge()], &[CHARGE]);
    let (run_id, _) = tune.finished(&token, deck_id).await;
    let route = tune_run_ratings_route(run_id.parse().unwrap());
    let body = json!({
        "scryfall_data_id": tune.id(CHARGE),
        "verdict": "down",
        "reason": "good_in_deck",
        "note": "\u{202e}Boots\u{200b} are how\u{200f} Namor survives\u{2066}",
    });
    let (status, reply) = tune.app.post(&route, body, Some(&token)).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{reply}");
    assert_eq!(
        ratings(&tune)
            .await
            .pop()
            .and_then(|rating| rating.3)
            .as_deref(),
        Some("Boots are how Namor survives")
    );
}

#[sqlx::test]
async fn a_note_reaches_no_model(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let (deck_id, run_id, _) = saved_cuts_of_charge_and_stone(&tune, &token).await;
    let route = tune_run_ratings_route(run_id.parse().unwrap());
    let down = json!({
        "scryfall_data_id": tune.id(CHARGE),
        "verdict": "down",
        "reason": "good_in_deck",
        "note": NOTE,
    });
    let (status, body) = tune.app.post(&route, down, Some(&token)).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");

    let before = tune.advisor.requests().len();
    tune.add(&token, deck_id, STUDY).await;
    tune.script(&[charge(), stone()], &[CHARGE, STONE]);
    let (next_run, _) = tune.finished(&token, deck_id).await;
    assert_ne!(next_run, run_id, "the changed deck got a new run");
    let asked = tune.advisor.requests();
    assert!(asked.len() > before, "the new run asked the model");
    for request in asked {
        let sent = format!("{request:?}");
        assert!(!sent.contains(NOTE), "the note went to a model: {sent}");
        assert!(!sent.contains("good_in_deck"), "the reason went to a model");
    }
}

#[sqlx::test]
async fn a_request_dropped_the_instant_its_run_is_stored_still_starts_the_run(pool: PgPool) {
    let tune = Tune::new(pool, default_limits()).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;
    tune.script(&[charge()], &[CHARGE]);

    // Polled one step at a time, and never again once the run's row can be seen.
    let mut request = Box::pin(tune.cuts(&token, deck_id));
    let started = std::time::Instant::now();
    while tune.runs().await.is_empty() {
        assert!(started.elapsed() < PATIENCE, "the run was never stored");
        tokio::select! {
            biased;
            (_, body) = &mut request => panic!("answered before the run was seen: {body}"),
            () = std::future::ready(()) => {}
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    drop(request);

    until("the run finishes", async || {
        tune.runs().await.iter().all(|run| run.0 == "ok")
    })
    .await;
    let (_, body) = tune.cuts(&token, deck_id).await;
    assert_eq!(body["outcome"], "cuts", "{body}");
    assert_eq!(body["runs_left"], 2, "one run was used: {body}");
}

#[sqlx::test]
async fn an_unchecked_proposal_that_breaks_with_no_cut_to_show_fails_and_gives_the_run_back(
    pool: PgPool,
) {
    let tune = unchecked(pool, ScriptedAdvisor::new()).await;
    let (token, _) = tune.tuner("tuner").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;
    // Quiet Study is a real card this deck doesn't hold, so the code drops the one cut.
    let dropped = json!({
        "card": 2, "name": STONE, "metrics": [],
        "reason": "Quiet Study does this job better than this card ever does in your deck.",
    });
    tune.advisor.push(Scripted::Broken(vec![
        r#"{"plan": "Attack.", "cuts": ["#.to_owned(),
        dropped.to_string(),
        r#",{"card": 1, "na"#.to_owned(),
    ]));
    let (_, run) = tune.finished(&token, deck_id).await;
    assert_eq!(run["state"], "failed", "{run}");
    assert_eq!(run["cuts"], json!([]));
    assert_eq!(run["runs_left"], 3, "the run is given back");
    assert_eq!(
        tune.runs().await[0].3,
        cost_micro_usd(PROPOSER, ScriptedAdvisor::USAGE),
        "it cost its one call, once"
    );

    // Asked again, the deck gets a run of its own; one whole cut to show is still a finished run.
    tune.advisor.push(broken_after_charge());
    let (_, run) = tune.finished(&token, deck_id).await;
    assert_eq!(run["state"], "done", "{run}");
    assert_eq!(run["cuts"].as_array().unwrap().len(), 1, "{run}");
    assert_eq!(run["runs_left"], 2);
}

/// A Tune open to every account, with one free run a day.
async fn open_to_everyone(pool: PgPool, advisor: ScriptedAdvisor) -> Tune {
    Tune::open_to(pool, Limits::new(1, 50), advisor, Audience::Everyone).await
}

/// The status of an account that has to verify its email first.
fn unverified_status() -> Value {
    json!({"enabled": true, "runs_left": 0, "paused": false, "needs_verified_email": true})
}

#[sqlx::test]
async fn an_unverified_account_gets_runs_as_soon_as_its_email_is_verified(pool: PgPool) {
    let tune = open_to_everyone(pool, ScriptedAdvisor::new()).await;
    let (token, user_id) = tune.app.register("free").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;
    assert_eq!(tune.status(&token).await, unverified_status());
    for route in [tune_cuts_route(deck_id), tune_adds_route(deck_id)] {
        let (status, body) = tune.app.post(&route, json!(null), Some(&token)).await;
        assert_eq!(status, StatusCode::OK, "{route}: {body}");
        assert_eq!(body, json!({"outcome": "no_runs_left"}), "{route}");
    }
    assert_eq!(tune.runs().await, [], "nothing is reserved");

    // More runs aren't what it lacks.
    let (status, _) = tune
        .app
        .post(TUNE_WANT_MORE_ROUTE, json!(null), Some(&token))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    tune.app.verify_email(&user_id).await;
    assert_eq!(
        tune.status(&token).await,
        json!({"enabled": true, "runs_left": 1, "paused": false}),
        "the same session, right after verifying"
    );
    tune.script(&[charge()], &[CHARGE]);
    let (_, run) = tune.finished(&token, deck_id).await;
    assert_eq!(run["state"], "done", "{run}");
}

#[sqlx::test]
async fn an_unverified_account_is_refused_the_same_way_while_tune_is_paused(pool: PgPool) {
    let tune = Tune::open_to(
        pool,
        Limits::new(1, 0),
        ScriptedAdvisor::new(),
        Audience::Everyone,
    )
    .await;
    let (token, _) = tune.app.register("free").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;
    let (_, body) = tune.cuts(&token, deck_id).await;
    assert_eq!(body, json!({"outcome": "no_runs_left"}));
    assert_eq!(tune.runs().await, []);
}

#[sqlx::test]
async fn an_account_that_changed_its_email_keeps_its_saved_answer_and_gets_no_run(pool: PgPool) {
    let tune = open_to_everyone(pool, ScriptedAdvisor::new()).await;
    let (token, _) = tune.app.register_verified("free").await;
    let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;
    tune.script(&[charge()], &[CHARGE]);
    tune.finished(&token, deck_id).await;
    sqlx::query("UPDATE users SET email_verified_at = NULL")
        .execute(&tune.pool)
        .await
        .unwrap();
    assert_eq!(tune.status(&token).await, unverified_status());
    let (_, body) = tune.cuts(&token, deck_id).await;
    assert_eq!(body["outcome"], "cuts", "{body}");
    assert_eq!(body["runs_left"], 0, "{body}");
    assert_eq!(tune.runs().await.len(), 1);
}

#[sqlx::test]
async fn a_granted_account_is_not_asked_to_verify_its_email(pool: PgPool) {
    for (audience, name) in [(Audience::Granted, "granted"), (Audience::Everyone, "open")] {
        let tune = Tune::open_to(
            pool.clone(),
            Limits::new(1, 50),
            ScriptedAdvisor::new(),
            audience,
        )
        .await;
        let (token, user_id) = tune.app.register(name).await;
        tune.grant(&user_id, Some(2)).await;
        assert_eq!(
            tune.status(&token).await,
            json!({"enabled": true, "runs_left": 2, "paused": false}),
            "{name}"
        );
        let deck_id = tune.deck(&token, "Two Heavens", &[CHARGE, STONE]).await;
        tune.script(&[charge()], &[CHARGE]);
        let (_, run) = tune.finished(&token, deck_id).await;
        assert_eq!(run["state"], "done", "{name}: {run}");
    }
}
