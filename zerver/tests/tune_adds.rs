//! Tune's Adds through the real router, with a scripted advisor in place of the model, and the
//! run store where Adds and Cuts share it.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test: helpers outside #[test] fns unwrap, and a panic is the failure report"
)]

mod common;

use std::sync::Arc;
use std::time::Duration;

use axum::http::StatusCode;
use common::{CardFixture, TestApp, card, seed_cards};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;
use zwipe::domain::tune::adds;
use zwipe::domain::tune::models::{
    Audience, CALL_LIMIT, CheckedAnswer, CheckedCut, CutsOutcome, Feature, KeyedRun, Limits,
    Rating, Reservation, RunKey, RunState, RunView, Settings, TokenUsage,
};
use zwipe::domain::tune::ports::{Checking, Efforts, NoAnswer, TuneRepository};
use zwipe::domain::tune::pricing::cost_micro_usd;
use zwipe::domain::tune::services::Service;
use zwipe::domain::{access, deck};
use zwipe::inbound::http::rate_limits::{Limit, RateLimits};
use zwipe::outbound::scripted_advisor::{Scripted, ScriptedAdvisor};
use zwipe::outbound::sqlx::postgres::Postgres;
use zwipe_core::http::contracts::tune::{TuneAction, TuneRatingReason, TuneVerdict};
use zwipe_core::http::paths::{
    tune_adds_route, tune_cuts_route, tune_run_events_route, tune_run_ratings_route, tune_run_route,
};

fn default_limits() -> Limits {
    Limits::new(3, 50)
}

#[sqlx::test]
async fn a_run_of_one_feature_is_never_served_or_named_for_the_other(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, user_id) = app.register_verified("tuner").await;
    let deck_id = app.create_deck(&token, "Two Heavens", "commander").await;
    let repo = Postgres::from_pool(pool);
    let cuts = RunKey {
        user_id: user_id.parse().unwrap(),
        deck_id,
        feature: Feature::Cuts,
        fingerprint: "f".to_owned(),
        prompt_version: "v",
        model: "m".to_owned(),
    };
    let adds = RunKey {
        feature: Feature::Adds,
        ..cuts.clone()
    };

    let cuts_run = Uuid::new_v4();
    assert_eq!(
        repo.reserve_run(cuts_run, &cuts, default_limits())
            .await
            .unwrap(),
        Reservation::Reserved
    );
    assert_eq!(
        repo.fetch_keyed_run(&adds).await.unwrap(),
        None,
        "a Cuts run at work is not named for Adds"
    );
    let adds_run = Uuid::new_v4();
    assert_eq!(
        repo.reserve_run(adds_run, &adds, default_limits())
            .await
            .unwrap(),
        Reservation::Reserved,
        "Adds starts its own run beside the Cuts run at work on the same deck"
    );

    let answer = |plan: &str| CheckedAnswer {
        plan: plan.to_owned(),
        ..CheckedAnswer::default()
    };
    repo.complete_run(cuts_run, TokenUsage::default(), 0, &answer("cuts"))
        .await
        .unwrap();
    assert_eq!(
        repo.fetch_keyed_run(&adds).await.unwrap(),
        Some(KeyedRun::Running { id: adds_run }),
        "the saved Cuts answer is not served for Adds"
    );
    repo.complete_run(adds_run, TokenUsage::default(), 0, &answer("adds"))
        .await
        .unwrap();
    for (key, id, plan) in [(&cuts, cuts_run, "cuts"), (&adds, adds_run, "adds")] {
        assert_eq!(
            repo.fetch_keyed_run(key).await.unwrap(),
            Some(KeyedRun::Finished {
                id,
                answer: answer(plan)
            }),
            "{:?}",
            key.feature
        );
        let today = repo.fetch_runs_today(key).await.unwrap();
        let ids: Vec<Uuid> = today.iter().map(|run| run.id).collect();
        assert_eq!(ids, [id], "{:?}", key.feature);
    }
}

#[sqlx::test]
async fn a_card_shown_as_an_add_takes_events_and_a_rating_and_reads_back_as_an_add(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, user_id) = app.register_verified("tuner").await;
    let user_id: Uuid = user_id.parse().unwrap();
    let deck_id = app.create_deck(&token, "Two Heavens", "commander").await;
    let repo = Postgres::from_pool(pool.clone());
    let key = RunKey {
        user_id,
        deck_id,
        feature: Feature::Adds,
        fingerprint: "f".to_owned(),
        prompt_version: "v",
        model: "m".to_owned(),
    };
    let run_id = Uuid::new_v4();
    repo.reserve_run(run_id, &key, default_limits())
        .await
        .unwrap();
    let shown = Uuid::new_v4();
    let not_shown = Uuid::new_v4();
    let add = CheckedCut {
        scryfall_data_id: shown,
        name: "Sol Ring".to_owned(),
        reason: "It speeds up every hand.".to_owned(),
        charts: Vec::new(),
    };
    let answer = CheckedAnswer {
        adds: vec![add.clone()],
        ..CheckedAnswer::default()
    };
    repo.complete_run(run_id, TokenUsage::default(), 0, &answer)
        .await
        .unwrap();

    let run = repo.fetch_run(user_id, run_id).await.unwrap().unwrap();
    assert_eq!(run.adds, [add]);
    assert_eq!(run.cuts, []);

    let rating = |scryfall_data_id| Rating {
        scryfall_data_id,
        verdict: TuneVerdict::Up,
        reason: None,
        note: None,
    };
    for action in [TuneAction::Add, TuneAction::Skip, TuneAction::Undo] {
        assert!(
            repo.record_event(user_id, run_id, shown, action)
                .await
                .unwrap(),
            "{action:?}"
        );
    }
    assert!(
        repo.record_rating(user_id, run_id, &rating(shown))
            .await
            .unwrap()
    );
    let rated = repo.fetch_rated(run_id).await.unwrap();
    assert_eq!(rated.len(), 1, "{rated:?}");
    assert_eq!(rated[0].scryfall_data_id, shown);
    assert_eq!(rated[0].verdict, Some(TuneVerdict::Up));
    assert!(
        !repo
            .record_event(user_id, run_id, not_shown, TuneAction::Add)
            .await
            .unwrap(),
        "a card the run never showed"
    );
    assert!(
        !repo
            .record_rating(user_id, run_id, &rating(not_shown))
            .await
            .unwrap(),
        "a card the run never showed"
    );
    assert!(
        !repo
            .record_event(Uuid::new_v4(), run_id, shown, TuneAction::Add)
            .await
            .unwrap(),
        "another account's run"
    );
}

#[sqlx::test]
async fn an_add_marked_bad_in_this_deck_is_stored_and_one_marked_good_in_it_is_refused(
    pool: PgPool,
) {
    let app = TestApp::new(pool.clone());
    let (token, user_id) = app.register_verified("tuner").await;
    let user_id: Uuid = user_id.parse().unwrap();
    let deck_id = app.create_deck(&token, "Two Heavens", "commander").await;
    let repo = Postgres::from_pool(pool.clone());
    let key = RunKey {
        user_id,
        deck_id,
        feature: Feature::Adds,
        fingerprint: "f".to_owned(),
        prompt_version: "v",
        model: "m".to_owned(),
    };
    let run_id = Uuid::new_v4();
    repo.reserve_run(run_id, &key, default_limits())
        .await
        .unwrap();
    let shown = Uuid::new_v4();
    let answer = CheckedAnswer {
        adds: vec![CheckedCut {
            scryfall_data_id: shown,
            name: "Sol Ring".to_owned(),
            reason: "It speeds up every hand.".to_owned(),
            charts: Vec::new(),
        }],
        ..CheckedAnswer::default()
    };
    repo.complete_run(run_id, TokenUsage::default(), 0, &answer)
        .await
        .unwrap();
    let down = |reason| Rating {
        scryfall_data_id: shown,
        verdict: TuneVerdict::Down,
        reason: Some(reason),
        note: None,
    };
    let stored = || async {
        let rows: Vec<(Uuid, String, Option<String>)> =
            sqlx::query_as("SELECT scryfall_data_id, verdict, reason FROM tune_ratings")
                .fetch_all(&pool)
                .await
                .unwrap();
        rows
    };

    assert!(
        repo.record_rating(user_id, run_id, &down(TuneRatingReason::BadInDeck))
            .await
            .unwrap(),
        "an add takes bad_in_deck"
    );
    let bad = [(shown, "down".to_owned(), Some("bad_in_deck".to_owned()))];
    assert_eq!(stored().await, bad);

    assert!(
        !repo
            .record_rating(user_id, run_id, &down(TuneRatingReason::GoodInDeck))
            .await
            .unwrap(),
        "good_in_deck is a cut's answer"
    );
    assert_eq!(stored().await, bad, "the refused rating replaced nothing");

    let rated = repo.fetch_rated(run_id).await.unwrap();
    assert_eq!(rated.len(), 1, "{rated:?}");
    assert_eq!(rated[0].verdict, Some(TuneVerdict::Down));
}

/// Tune with no router in front of it.
type Tune = Service<
    Postgres,
    deck::services::Service<Postgres, Postgres>,
    Postgres,
    access::services::Service<Postgres>,
>;

/// The colorless cards the catalog holds, best rank first, and what each one says.
const COLORLESS: [(&str, &str); 7] = [
    ("Sol Ring", "{T}: Add {C}{C}."),
    ("Arcane Signet", "{T}: Add one mana of any color."),
    ("Mind Stone", "{T}: Add {C}."),
    ("Thought Vessel", "You have no maximum hand size."),
    (
        "Wayfarer's Bauble",
        "Search your library for a basic land card.",
    ),
    (
        "Skullclamp",
        "Whenever equipped creature dies, draw two cards.",
    ),
    (
        "Swiftfoot Boots",
        "Equipped creature has hexproof and haste.",
    ),
];

/// A red card, which a deck with no color can't play.
const RED: &str = "Lightning Bolt";

/// Seeds [`COLORLESS`], [`RED`] and `more`, every one of them printed on paper.
async fn seed_catalog(pool: &PgPool, more: Vec<CardFixture>) {
    let mut cards: Vec<CardFixture> = COLORLESS
        .iter()
        .zip(1..)
        .map(|((name, text), rank)| {
            card(name)
                .type_line("Artifact")
                .oracle_text(text)
                .edhrec_rank(rank)
                .commander_legal()
        })
        .collect();
    cards.push(
        card(RED)
            .mono("R")
            .type_line("Instant")
            .oracle_text("Lightning Bolt deals 3 damage to any target.")
            .edhrec_rank(8)
            .commander_legal(),
    );
    cards.extend(more);
    seed_cards(pool, &cards).await;
    sqlx::query("UPDATE scryfall_data SET games = '{paper}'")
        .execute(pool)
        .await
        .unwrap();
}

/// Tune open to every account over a catalog of [`COLORLESS`] and [`RED`], asking `advisor`.
async fn tune(pool: &PgPool, advisor: &ScriptedAdvisor) -> Tune {
    seed_catalog(pool, Vec::new()).await;
    let db = Postgres::from_pool(pool.clone());
    Service::new(
        db.clone(),
        deck::services::Service::new(db.clone(), db.clone()),
        db.clone(),
        access::services::Service::new(db),
        Some(Arc::new(advisor.clone())),
        Settings {
            model: "claude-haiku-5-5".to_owned(),
            checking: Checking {
                each_cut: true,
                model: "claude-haiku-5-5".to_owned(),
            },
            limits: default_limits(),
            efforts: Efforts::default(),
            audience: Audience::Everyone,
            down_for: Duration::from_secs(1),
        },
        None,
    )
}

/// The run a request for adds answered with.
fn running(outcome: &CutsOutcome) -> Uuid {
    let CutsOutcome::Running { run_id, .. } = *outcome else {
        panic!("not a run to read: {outcome:?}");
    };
    run_id
}

/// Run `run_id` once it is no longer at work.
async fn ended(pool: &PgPool, user_id: Uuid, run_id: Uuid) -> RunView {
    let repo = Postgres::from_pool(pool.clone());
    for _ in 0..200 {
        let run = repo.fetch_run(user_id, run_id).await.unwrap().unwrap();
        if run.state != RunState::Running {
            return run;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("run {run_id} never ended");
}

/// The notes run `run_id` stored, for a failed assert to show.
async fn notes(pool: &PgPool, run_id: Uuid) -> serde_json::Value {
    sqlx::query_scalar("SELECT answer -> 'notes' FROM tune_runs WHERE id = $1")
        .bind(run_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn a_run_of_adds_asks_once_shows_the_picks_that_hold_up_and_is_saved(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, user_id) = app.register_verified("tuner").await;
    let user_id: Uuid = user_id.parse().unwrap();
    let deck_id = app.create_deck(&token, "No Colors", "commander").await;
    let advisor = ScriptedAdvisor::new();
    let tune = tune(&pool, &advisor).await;
    advisor.push(Scripted::Answer(json!({
        "plan": "Artifacts that pay for themselves.",
        "adds": [
            {
                "candidate": 201,
                "name": "Sol Ring",
                "card_text": "Add {C}{C}",
                "reason": "The deck has no fast mana, and this gets its bigger spells out early.",
                "metrics": [],
            },
            {
                "candidate": 206,
                "name": "Skullclamp",
                "card_text": "draw two cards",
                "reason": "Small creatures turn into fresh cards when they trade in combat.",
                "metrics": [],
            },
            {
                "candidate": 209,
                "name": RED,
                "card_text": "deals 3 damage to any target",
                "reason": "Cheap removal the deck can point at an early blocker or a face.",
                "metrics": [],
            },
        ],
    })));

    let run_id = running(&tune.adds(user_id, deck_id).await.unwrap());
    let run = ended(&pool, user_id, run_id).await;
    let notes = notes(&pool, run_id).await;
    assert_eq!(run.state, RunState::Done, "{notes}");
    assert_eq!(run.cuts, [], "a run of adds cuts nothing");
    let names: Vec<&str> = run.adds.iter().map(|add| add.name.as_str()).collect();
    assert_eq!(
        names.get(..2),
        Some(["Sol Ring", "Skullclamp"].as_slice()),
        "the model's picks come first: {notes}"
    );
    assert!(names.len() <= adds::prompt::SHOWN, "{names:?}");
    assert!(
        !names.contains(&RED),
        "a card outside the deck's colors is never shown: {names:?}"
    );

    let requests = advisor.requests();
    assert_eq!(requests.len(), 1, "one call, and no check of any pick");
    assert_eq!(requests[0].max_tokens, adds::prompt::MAX_TOKENS);
    assert_eq!(requests[0].system, adds::prompt::system());
    assert!(
        !requests[0].user.contains(RED),
        "the list holds no card outside the deck's colors"
    );

    let again = running(&tune.adds(user_id, deck_id).await.unwrap());
    assert_eq!(again, run_id, "the saved answer is named, not run again");
    assert_eq!(advisor.requests().len(), 1, "a saved answer asks nothing");
    let used = Postgres::from_pool(pool.clone())
        .fetch_used(user_id)
        .await
        .unwrap();
    assert_eq!(
        used.runs_today, 1,
        "the run cost one run, the saved answer none"
    );
}

#[sqlx::test]
async fn a_run_of_adds_whose_call_gives_no_pick_fails_with_no_adds(pool: PgPool) {
    for (username, reply) in [
        ("cutoff", Scripted::NoAnswer(NoAnswer::CutOff)),
        (
            "broken",
            Scripted::Broken(vec![
                r#"{"plan": "Artifacts", "adds": [{"candidate": 201, "#.to_owned(),
            ]),
        ),
    ] {
        let app = TestApp::new(pool.clone());
        let (token, user_id) = app.register_verified(username).await;
        let user_id: Uuid = user_id.parse().unwrap();
        let deck_id = app.create_deck(&token, "No Colors", "commander").await;
        let advisor = ScriptedAdvisor::new();
        let tune = tune(&pool, &advisor).await;
        advisor.push(reply);

        let run_id = running(&tune.adds(user_id, deck_id).await.unwrap());
        let run = ended(&pool, user_id, run_id).await;
        assert_eq!(run.state, RunState::Failed, "{username}");
        assert_eq!(run.adds, [], "no place is filled by code alone: {username}");
        assert_eq!(advisor.requests().len(), 1, "{username}");
    }
}

#[sqlx::test]
async fn a_run_of_adds_with_no_card_to_pick_from_asks_nothing_and_costs_no_run(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, user_id) = app.register_verified("tuner").await;
    let user_id: Uuid = user_id.parse().unwrap();
    let deck_id = app.create_deck(&token, "No Colors", "commander").await;
    let advisor = ScriptedAdvisor::new();
    let tune = tune(&pool, &advisor).await;
    sqlx::query("UPDATE scryfall_data SET games = '{mtgo}'")
        .execute(&pool)
        .await
        .unwrap();

    let run_id = running(&tune.adds(user_id, deck_id).await.unwrap());
    let run = ended(&pool, user_id, run_id).await;
    let notes = notes(&pool, run_id).await;
    assert_eq!(run.state, RunState::Failed, "{notes}");
    assert_eq!(run.failure, None, "no provider refused anything: {notes}");
    assert_eq!(run.adds, [], "{notes}");
    assert_eq!(advisor.requests().len(), 0, "nothing is asked: {notes}");
    let used = Postgres::from_pool(pool.clone())
        .fetch_used(user_id)
        .await
        .unwrap();
    assert_eq!(used.runs_today, 0, "a run that asked nothing is given back");
}

#[sqlx::test]
async fn a_run_of_adds_whose_call_breaks_after_a_pick_keeps_that_pick(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, user_id) = app.register_verified("tuner").await;
    let user_id: Uuid = user_id.parse().unwrap();
    let deck_id = app.create_deck(&token, "No Colors", "commander").await;
    let advisor = ScriptedAdvisor::new();
    let tune = tune(&pool, &advisor).await;
    let pick = json!({
        "candidate": 201,
        "name": "Sol Ring",
        "card_text": "Add {C}{C}",
        "reason": "The deck has no fast mana, and this gets its bigger spells out early.",
        "metrics": [],
    });
    advisor.push(Scripted::Broken(vec![
        r#"{"plan": "Artifacts.", "adds": ["#.to_owned(),
        pick.to_string(),
        r#", {"candidate": 202, "name": "Arc"#.to_owned(),
    ]));

    let run_id = running(&tune.adds(user_id, deck_id).await.unwrap());
    let run = ended(&pool, user_id, run_id).await;
    let notes = notes(&pool, run_id).await;
    assert_eq!(run.state, RunState::Done, "{notes}");
    assert_eq!(
        run.adds.first().map(|add| add.name.as_str()),
        Some("Sol Ring"),
        "{notes}"
    );
    assert!(
        notes.to_string().contains("proposal stream failed"),
        "{notes}"
    );
}

/// A reason no check has a quarrel with, whatever the card.
/// Waits until `done` says so, for work the run does on its own task.
async fn until(what: &str, mut done: impl FnMut() -> bool) {
    let start = std::time::Instant::now();
    while !done() {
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

/// Each stored run as (status, tokens in, tokens out, cost), oldest first.
async fn stored_runs(pool: &PgPool) -> Vec<(String, i32, i32, i64)> {
    sqlx::query_as(
        "SELECT status, tokens_in, tokens_out, cost_micro_usd FROM tune_runs ORDER BY created_at",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

/// What a call that hangs has reported: the list's reading, and some of its writing.
const HUNG: TokenUsage = TokenUsage {
    tokens_in: 12_000,
    tokens_out: 800,
};

#[sqlx::test]
async fn a_call_for_adds_dropped_at_its_time_limit_costs_what_it_had_reported(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, user_id) = app.register_verified("tuner").await;
    let user_id: Uuid = user_id.parse().unwrap();
    let deck_id = app.create_deck(&token, "No Colors", "commander").await;
    let advisor = ScriptedAdvisor::new();
    let tune = tune(&pool, &advisor).await;

    // The one call hangs before a pick, so the run fails with nothing shown.
    advisor.push(Scripted::Hangs(HUNG, Vec::new()));
    let run_id = running(&tune.adds(user_id, deck_id).await.unwrap());
    until("the call is out", || advisor.requests().len() == 1).await;
    pass_time(CALL_LIMIT).await;
    let run = ended(&pool, user_id, run_id).await;
    let notes = notes(&pool, run_id).await;
    assert_eq!(run.state, RunState::Failed, "{notes}");
    assert_eq!(run.adds, [], "{notes}");
    assert_eq!(
        advisor.requests().len(),
        1,
        "nothing else is asked: {notes}"
    );
    // The model the service of these tests asks.
    let cost = cost_micro_usd("claude-haiku-5-5", HUNG);
    assert_eq!(
        stored_runs(&pool).await,
        [("failed".to_owned(), 12_000, 800, cost)],
        "{notes}"
    );
    let used = Postgres::from_pool(pool.clone())
        .fetch_used(user_id)
        .await
        .unwrap();
    assert_eq!(used.runs_today, 0, "a failed run is given back");
}

const REASON: &str = "The deck has no fast mana, and this gets its bigger spells out early.";

/// Runs adds on `deck_id` with the model picking `names` in that order, numbered from 201 as
/// the list numbers its first cards and quoting all of each one's text, and gives back the
/// finished run.
async fn run_picking(
    tune: &Tune,
    advisor: &ScriptedAdvisor,
    pool: &PgPool,
    (user_id, deck_id): (Uuid, Uuid),
    names: &[&str],
) -> (Uuid, RunView) {
    let picks: Vec<Value> = names
        .iter()
        .zip(201..)
        .map(|(name, candidate)| {
            let text = COLORLESS
                .iter()
                .find_map(|(card, text)| (card == name).then_some(*text))
                .unwrap();
            pick(candidate, name, text, REASON)
        })
        .collect();
    advisor.push(Scripted::Answer(json!({
        "plan": "Artifacts that pay for themselves.",
        "adds": picks,
    })));
    let run_id = running(&tune.adds(user_id, deck_id).await.unwrap());
    let run = ended(pool, user_id, run_id).await;
    let notes = notes(pool, run_id).await;
    assert_eq!(run.state, RunState::Done, "{notes}");
    (run_id, run)
}

/// Puts [`RED`] in deck `deck_id`, so the deck is no longer the one its saved answer is for.
async fn change_deck(pool: &PgPool, deck_id: Uuid) {
    sqlx::query(
        "INSERT INTO deck_cards (deck_id, scryfall_data_id, oracle_id, quantity, board)
         SELECT $1, id, oracle_id, 1, 'deck' FROM scryfall_data WHERE name = $2",
    )
    .bind(deck_id)
    .bind(RED)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test]
async fn a_second_run_on_a_changed_deck_shows_none_of_the_cards_the_first_showed(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, user_id) = app.register_verified("tuner").await;
    let user_id: Uuid = user_id.parse().unwrap();
    let deck_id = app.create_deck(&token, "No Colors", "commander").await;
    let advisor = ScriptedAdvisor::new();
    let tune = tune(&pool, &advisor).await;

    let five: Vec<&str> = COLORLESS.iter().take(5).map(|(name, _)| *name).collect();
    let (first_id, first) = run_picking(&tune, &advisor, &pool, (user_id, deck_id), &five).await;
    let shown: Vec<String> = first.adds.iter().map(|add| add.name.clone()).collect();
    assert_eq!(shown, five, "{}", notes(&pool, first_id).await);
    let left: Vec<&str> = COLORLESS
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| !shown.iter().any(|seen| seen == name))
        .collect();
    assert_eq!(left.len(), 2, "{left:?}");

    let again = running(&tune.adds(user_id, deck_id).await.unwrap());
    assert_eq!(
        again, first_id,
        "the deck as it was still gets its saved answer"
    );
    assert_eq!(advisor.requests().len(), 1, "a saved answer asks nothing");

    change_deck(&pool, deck_id).await;
    let (second_id, second) = run_picking(&tune, &advisor, &pool, (user_id, deck_id), &left).await;
    assert_ne!(second_id, first_id, "a changed deck gets a run of its own");
    let notes = notes(&pool, second_id).await;
    let names: Vec<&str> = second.adds.iter().map(|add| add.name.as_str()).collect();
    assert_eq!(names, left, "{notes}");
    let requests = advisor.requests();
    assert_eq!(requests.len(), 2);
    for seen in &shown {
        assert!(
            !names.contains(&seen.as_str()),
            "{seen} was shown by the first run: {names:?}"
        );
        assert!(
            !requests[1].user.contains(seen.as_str()),
            "{seen} was shown by the first run and is not in the list the model picks from"
        );
    }
    for name in &left {
        assert!(
            requests[1].user.contains(name),
            "{name} was never shown and is still in the list"
        );
    }
}

/// Puts one copy of the card named `name` on deck `deck_id`'s main board, as adding it does.
async fn put_in_deck(pool: &PgPool, deck_id: Uuid, name: &str) {
    let added = sqlx::query(
        "INSERT INTO deck_cards (deck_id, scryfall_data_id, oracle_id, quantity, board)
         SELECT $1, id, oracle_id, 1, 'deck' FROM scryfall_data WHERE name = $2",
    )
    .bind(deck_id)
    .bind(name)
    .execute(pool)
    .await
    .unwrap();
    assert_eq!(added.rows_affected(), 1, "{name}");
}

/// Takes the card named `name` out of deck `deck_id`.
async fn take_out_of_deck(pool: &PgPool, deck_id: Uuid, name: &str) {
    let taken = sqlx::query(
        "DELETE FROM deck_cards
         WHERE deck_id = $1
           AND scryfall_data_id IN (SELECT id FROM scryfall_data WHERE name = $2)",
    )
    .bind(deck_id)
    .bind(name)
    .execute(pool)
    .await
    .unwrap();
    assert_eq!(taken.rows_affected(), 1, "{name}");
}

/// How many runs are stored, whoever they are for.
async fn runs_stored(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM tune_runs")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// What a request for adds answered with: the run to read and the runs left today.
fn named(outcome: &CutsOutcome) -> (Uuid, u32) {
    let CutsOutcome::Running { run_id, runs_left } = *outcome else {
        panic!("not a run to read: {outcome:?}");
    };
    (run_id, runs_left)
}

/// A run of adds shows five cards, the player adds `added` of them to the deck, and adds are
/// asked for again: the same run is named, nothing is stored or asked, and no run is used.
async fn a_deck_that_gained_proposed_cards_is_served_its_run(pool: PgPool, added: &[&str]) {
    let app = TestApp::new(pool.clone());
    let (token, user_id) = app.register_verified("tuner").await;
    let user_id: Uuid = user_id.parse().unwrap();
    let deck_id = app.create_deck(&token, "No Colors", "commander").await;
    let advisor = ScriptedAdvisor::new();
    let tune = tune(&pool, &advisor).await;

    let five: Vec<&str> = COLORLESS.iter().take(5).map(|(name, _)| *name).collect();
    let (run_id, run) = run_picking(&tune, &advisor, &pool, (user_id, deck_id), &five).await;
    let shown: Vec<&str> = run.adds.iter().map(|add| add.name.as_str()).collect();
    assert_eq!(shown, five, "{}", notes(&pool, run_id).await);
    let (unchanged, runs_left) = named(&tune.adds(user_id, deck_id).await.unwrap());
    assert_eq!(unchanged, run_id, "the deck as it was gets its saved run");

    for name in added {
        put_in_deck(&pool, deck_id, name).await;
    }
    let (again, left_after) = named(&tune.adds(user_id, deck_id).await.unwrap());
    assert_eq!(
        again, run_id,
        "the deck gained only cards the run proposed: {added:?}"
    );
    assert_eq!(runs_stored(&pool).await, 1, "no second run is stored");
    assert_eq!(advisor.requests().len(), 1, "the saved run asks nothing");
    assert_eq!(left_after, runs_left, "the saved run uses no run");
    let reread = ended(&pool, user_id, again).await;
    assert_eq!(reread.adds, run.adds, "the cards not yet swiped are kept");
}

#[sqlx::test]
async fn a_deck_that_gained_one_card_its_run_of_adds_proposed_is_served_that_run(pool: PgPool) {
    a_deck_that_gained_proposed_cards_is_served_its_run(pool, &["Sol Ring"]).await;
}

#[sqlx::test]
async fn a_deck_that_gained_two_cards_its_run_of_adds_proposed_is_served_that_run(pool: PgPool) {
    a_deck_that_gained_proposed_cards_is_served_its_run(pool, &["Sol Ring", "Mind Stone"]).await;
}

#[sqlx::test]
async fn a_deck_that_gained_a_proposed_card_and_lost_another_card_gets_a_new_run(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, user_id) = app.register_verified("tuner").await;
    let user_id: Uuid = user_id.parse().unwrap();
    let deck_id = app.create_deck(&token, "No Colors", "commander").await;
    let advisor = ScriptedAdvisor::new();
    let tune = tune(&pool, &advisor).await;
    put_in_deck(&pool, deck_id, RED).await;

    let five: Vec<&str> = COLORLESS.iter().take(5).map(|(name, _)| *name).collect();
    let (first_id, first) = run_picking(&tune, &advisor, &pool, (user_id, deck_id), &five).await;
    let shown: Vec<&str> = first.adds.iter().map(|add| add.name.as_str()).collect();
    assert_eq!(shown, five, "{}", notes(&pool, first_id).await);
    let (_, runs_left) = named(&tune.adds(user_id, deck_id).await.unwrap());

    put_in_deck(&pool, deck_id, "Sol Ring").await;
    take_out_of_deck(&pool, deck_id, RED).await;
    let left: Vec<&str> = COLORLESS.iter().skip(5).map(|(name, _)| *name).collect();
    advisor.push(Scripted::Answer(json!({
        "plan": "Artifacts that pay for themselves.",
        "adds": left
            .iter()
            .zip(201..)
            .map(|(name, candidate)| {
                let text = COLORLESS
                    .iter()
                    .find_map(|(card, text)| (card == name).then_some(*text))
                    .unwrap();
                pick(candidate, name, text, REASON)
            })
            .collect::<Vec<Value>>(),
    })));
    let (second_id, left_after) = named(&tune.adds(user_id, deck_id).await.unwrap());
    assert_ne!(
        second_id, first_id,
        "a deck that also lost a card isn't the one the run saw"
    );
    ended(&pool, user_id, second_id).await;
    assert_eq!(runs_stored(&pool).await, 2, "a run of its own is stored");
    assert_eq!(advisor.requests().len(), 2, "and asks the model");
    assert_eq!(left_after, runs_left.saturating_sub(1), "and uses a run");
}

#[sqlx::test]
async fn a_card_shown_eight_days_ago_can_be_shown_again(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, user_id) = app.register_verified("tuner").await;
    let user_id: Uuid = user_id.parse().unwrap();
    let deck_id = app.create_deck(&token, "No Colors", "commander").await;
    let advisor = ScriptedAdvisor::new();
    let tune = tune(&pool, &advisor).await;
    let repo = Postgres::from_pool(pool.clone());

    let (first_id, first) =
        run_picking(&tune, &advisor, &pool, (user_id, deck_id), &["Sol Ring"]).await;
    let mut shown: Vec<String> = first
        .adds
        .iter()
        .map(|add| add.name.to_lowercase())
        .collect();
    shown.sort_unstable();
    let mut held = repo.fetch_shown_adds(user_id, deck_id).await.unwrap();
    held.sort_unstable();
    assert_eq!(held, shown, "a run of today holds its cards out");
    assert_eq!(
        repo.fetch_shown_adds(user_id, Uuid::new_v4())
            .await
            .unwrap(),
        Vec::<String>::new(),
        "another deck holds nothing out"
    );

    let aged = "UPDATE tune_runs SET created_at = now() - make_interval(days => $2) WHERE id = $1";
    sqlx::query(aged)
        .bind(first_id)
        .bind(6)
        .execute(&pool)
        .await
        .unwrap();
    held = repo.fetch_shown_adds(user_id, deck_id).await.unwrap();
    held.sort_unstable();
    assert_eq!(held, shown, "a run six days old still holds its cards out");
    sqlx::query(aged)
        .bind(first_id)
        .bind(8)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        repo.fetch_shown_adds(user_id, deck_id).await.unwrap(),
        Vec::<String>::new(),
        "a run eight days old holds nothing out"
    );

    change_deck(&pool, deck_id).await;
    let (second_id, second) =
        run_picking(&tune, &advisor, &pool, (user_id, deck_id), &["Sol Ring"]).await;
    let notes = notes(&pool, second_id).await;
    assert_eq!(
        second.adds.first().map(|add| add.name.as_str()),
        Some("Sol Ring"),
        "{notes}"
    );
    let requests = advisor.requests();
    for (name, _) in COLORLESS {
        assert!(
            requests[1].user.contains(name),
            "{name} is back in the list"
        );
    }
}

/// Notes `name` as held out of deck `deck_id`'s card search since `days_ago` days, for the
/// reason `source`, as the deck's adapter does when the player removes or skips it.
async fn suppress(pool: &PgPool, deck_id: Uuid, name: &str, source: &str, days_ago: i32) {
    sqlx::query(
        "INSERT INTO deck_card_suppressions (deck_id, oracle_id, source, suppressed_at)
         SELECT $1, oracle_id, $3, now() - make_interval(days => $4)
         FROM scryfall_data WHERE name = $2
         ON CONFLICT (deck_id, oracle_id) DO UPDATE SET
             source = EXCLUDED.source, suppressed_at = EXCLUDED.suppressed_at",
    )
    .bind(deck_id)
    .bind(name)
    .bind(source)
    .bind(days_ago)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test]
async fn a_card_removed_today_is_left_out_and_one_removed_31_days_ago_can_come_back(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, user_id) = app.register_verified("tuner").await;
    let user_id: Uuid = user_id.parse().unwrap();
    let deck_id = app.create_deck(&token, "No Colors", "commander").await;
    let advisor = ScriptedAdvisor::new();
    let tune = tune(&pool, &advisor).await;
    let repo = Postgres::from_pool(pool.clone());

    suppress(&pool, deck_id, "Sol Ring", "removal", 0).await;
    suppress(&pool, deck_id, "Mind Stone", "skip", 0).await;
    assert_eq!(
        repo.fetch_removed_cards(deck_id).await.unwrap(),
        ["sol ring"],
        "a removal of today is held out, a skip is not"
    );
    assert_eq!(
        repo.fetch_removed_cards(Uuid::new_v4()).await.unwrap(),
        Vec::<String>::new(),
        "another deck holds nothing out"
    );

    // The model names the removed card all the same: it is not in the list, so it is not shown.
    advisor.push(Scripted::Answer(json!({
        "plan": "Artifacts that pay for themselves.",
        "adds": [
            pick(201, "Sol Ring", COLORLESS[0].1, REASON),
            pick(202, "Mind Stone", COLORLESS[2].1, REASON),
        ],
    })));
    let first_id = running(&tune.adds(user_id, deck_id).await.unwrap());
    let first = ended(&pool, user_id, first_id).await;
    let first_notes = notes(&pool, first_id).await;
    assert_eq!(first.state, RunState::Done, "{first_notes}");
    let names: Vec<&str> = first.adds.iter().map(|add| add.name.as_str()).collect();
    assert!(
        !names.contains(&"Sol Ring"),
        "removed today: {names:?} {first_notes}"
    );
    assert!(
        names.contains(&"Mind Stone"),
        "a skipped card is still offered: {names:?} {first_notes}"
    );
    let requests = advisor.requests();
    assert!(
        !requests[0].user.contains("Sol Ring"),
        "a card removed today is not in the list the model picks from"
    );

    suppress(&pool, deck_id, "Sol Ring", "removal", 29).await;
    assert_eq!(
        repo.fetch_removed_cards(deck_id).await.unwrap(),
        ["sol ring"],
        "a removal 29 days old is still held out"
    );
    suppress(&pool, deck_id, "Sol Ring", "removal", 31).await;
    assert_eq!(
        repo.fetch_removed_cards(deck_id).await.unwrap(),
        Vec::<String>::new(),
        "a removal 31 days old holds nothing out"
    );

    change_deck(&pool, deck_id).await;
    let (second_id, second) =
        run_picking(&tune, &advisor, &pool, (user_id, deck_id), &["Sol Ring"]).await;
    assert_eq!(
        second.adds.first().map(|add| add.name.as_str()),
        Some("Sol Ring"),
        "{}",
        notes(&pool, second_id).await
    );
    assert!(
        advisor.requests()[1].user.contains("Sol Ring"),
        "a card removed 31 days ago is back in the list"
    );
}

#[sqlx::test]
async fn a_card_on_the_maybeboard_is_left_out_and_is_offered_once_it_is_off_it(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, user_id) = app.register_verified("tuner").await;
    let user_id: Uuid = user_id.parse().unwrap();
    let deck_id = app.create_deck(&token, "No Colors", "commander").await;
    let advisor = ScriptedAdvisor::new();
    let tune = tune(&pool, &advisor).await;

    sqlx::query(
        "INSERT INTO deck_cards (deck_id, scryfall_data_id, oracle_id, quantity, board)
         SELECT $1, id, oracle_id, 1, 'maybeboard' FROM scryfall_data WHERE name = 'Sol Ring'",
    )
    .bind(deck_id)
    .execute(&pool)
    .await
    .unwrap();

    // The model names the maybeboard card all the same: it is not in the list, so it is not
    // shown.
    advisor.push(Scripted::Answer(json!({
        "plan": "Artifacts that pay for themselves.",
        "adds": [
            pick(201, "Sol Ring", COLORLESS[0].1, REASON),
            pick(202, "Mind Stone", COLORLESS[2].1, REASON),
        ],
    })));
    let first_id = running(&tune.adds(user_id, deck_id).await.unwrap());
    let first = ended(&pool, user_id, first_id).await;
    let first_notes = notes(&pool, first_id).await;
    assert_eq!(first.state, RunState::Done, "{first_notes}");
    let names: Vec<&str> = first.adds.iter().map(|add| add.name.as_str()).collect();
    assert!(
        !names.contains(&"Sol Ring"),
        "on the maybeboard: {names:?} {first_notes}"
    );
    assert!(
        names.contains(&"Mind Stone"),
        "a card on no board is still offered: {names:?} {first_notes}"
    );
    assert!(
        !advisor.requests()[0].user.contains("Sol Ring"),
        "a maybeboard card is not in the list the model picks from"
    );

    sqlx::query("DELETE FROM deck_cards WHERE deck_id = $1")
        .bind(deck_id)
        .execute(&pool)
        .await
        .unwrap();
    change_deck(&pool, deck_id).await;
    let (second_id, second) =
        run_picking(&tune, &advisor, &pool, (user_id, deck_id), &["Sol Ring"]).await;
    assert_eq!(
        second.adds.first().map(|add| add.name.as_str()),
        Some("Sol Ring"),
        "{}",
        notes(&pool, second_id).await
    );
    assert!(
        advisor.requests()[1].user.contains("Sol Ring"),
        "a card taken off the maybeboard is back in the list"
    );
}

#[sqlx::test]
async fn a_call_for_adds_is_dropped_once_five_picks_are_shown_and_costs_what_it_had_reported(
    pool: PgPool,
) {
    let app = TestApp::new(pool.clone());
    let (token, user_id) = app.register_verified("tuner").await;
    let user_id: Uuid = user_id.parse().unwrap();
    let deck_id = app.create_deck(&token, "No Colors", "commander").await;
    // An eighth colorless card, seeded before the catalog so it is on paper with the rest.
    let eighth = card("Hedron Archive")
        .type_line("Artifact")
        .oracle_text("{T}: Add {C}{C}.")
        .edhrec_rank(9)
        .commander_legal();
    seed_cards(&pool, &[eighth]).await;
    // The call is let through one step at a time, so it is still out when its picks land.
    let advisor = ScriptedAdvisor::held();
    let tune = tune(&pool, &advisor).await;

    let mut texts: Vec<(&str, &str)> = COLORLESS.to_vec();
    texts.push(("Hedron Archive", "{T}: Add {C}{C}."));
    assert_eq!(texts.len(), 8);
    // The model picks from the bottom of the list up, so the order shown is the model's and
    // not the list's.
    let picks: Vec<Value> = texts
        .iter()
        .zip(201..209)
        .rev()
        .map(|((name, text), candidate)| pick(candidate, name, text, REASON))
        .collect();
    let picked: Vec<&str> = texts.iter().rev().map(|(name, _)| *name).collect();
    advisor.push(Scripted::Answer(json!({
        "plan": "Artifacts that pay for themselves.",
        "adds": picks,
    })));
    let run_id = running(&tune.adds(user_id, deck_id).await.unwrap());
    // The request goes out and the answer's text arrives; the call's own end is never let
    // through, so only dropping it ends the run.
    advisor.let_through(2);
    let run = ended(&pool, user_id, run_id).await;
    let notes = notes(&pool, run_id).await;
    assert_eq!(run.state, RunState::Done, "{notes}");
    let names: Vec<&str> = run.adds.iter().map(|add| add.name.as_str()).collect();
    assert_eq!(names, picked[..5], "the first five, as picked: {notes}");
    assert_eq!(advisor.requests().len(), 1, "{notes}");
    // What the scripted call had reported when it was dropped: twice what it would have said
    // it used had it ended.
    let reported = ScriptedAdvisor::USAGE.plus(ScriptedAdvisor::USAGE);
    let cost = cost_micro_usd("claude-haiku-5-5", reported);
    assert_eq!(
        stored_runs(&pool).await,
        [(
            "ok".to_owned(),
            i32::try_from(reported.tokens_in).unwrap(),
            i32::try_from(reported.tokens_out).unwrap(),
            cost
        )],
        "{notes}"
    );
    let used = Postgres::from_pool(pool.clone())
        .fetch_used(user_id)
        .await
        .unwrap();
    assert_eq!(used.runs_today, 1, "a finished run is used");
}

/// A colorless commander, so its deck picks from [`COLORLESS`].
const COMMANDER: &str = "Karn, Test Golem";

/// A pick of `name`, which the list numbers `candidate`, quoting `card_text` from the card.
fn pick(candidate: u32, name: &str, card_text: &str, reason: &str) -> Value {
    json!({
        "candidate": candidate,
        "name": name,
        "card_text": card_text,
        "reason": reason,
        "metrics": [],
    })
}

#[sqlx::test]
async fn adds_through_the_router_start_read_back_take_a_rating_and_events_and_leave_cuts_alone(
    pool: PgPool,
) {
    let limits = RateLimits {
        tune_progress: Limit {
            period: Duration::from_millis(1),
            burst: 10_000,
        },
        ..RateLimits::default().with_every_period(Duration::from_secs(3600))
    };
    let advisor = ScriptedAdvisor::new();
    let model = "claude-haiku-5-5";
    let checking = Checking {
        each_cut: true,
        model: model.to_owned(),
    };
    let app = TestApp::with_tune_models(
        pool.clone(),
        &limits,
        Some(Arc::new(advisor.clone())),
        default_limits(),
        Audience::Everyone,
        (model, checking),
    );
    let commander = card(COMMANDER)
        .type_line("Legendary Artifact Creature — Golem")
        .oracle_text("Vigilance")
        .edhrec_rank(9)
        .commander_legal();
    let commander_id = commander.id();
    let commander_oracle_id = commander.oracle_id().unwrap();
    seed_catalog(&pool, vec![commander]).await;
    // Every colorless card is played with the commander, the first in the list the most.
    let played: Vec<Value> = COLORLESS
        .iter()
        .zip([900, 850, 800, 750, 700, 650, 600])
        .map(|((name, _), num_decks)| {
            json!({
                "name": name,
                "synergy": 0.0,
                "num_decks": num_decks,
                "potential_decks": 1_000,
            })
        })
        .collect();
    sqlx::query(
        "INSERT INTO commander_synergy (oracle_id, commander_name, payload) VALUES ($1, $2, $3)",
    )
    .bind(commander_oracle_id)
    .bind(COMMANDER)
    .bind(sqlx::types::Json(
        json!({"lists": [{"tag": "topcards", "cards": played}]}),
    ))
    .execute(&pool)
    .await
    .unwrap();

    let (token, _) = app.register_verified("tuner").await;
    let deck_id = app.create_deck(&token, "Golems", "commander").await;
    let token = Some(token.as_str());
    sqlx::query("UPDATE decks SET commander_id = $1 WHERE id = $2")
        .bind(commander_id)
        .bind(deck_id)
        .execute(&pool)
        .await
        .unwrap();

    let (status, cuts_before) = app
        .post(&tune_cuts_route(deck_id), json!(null), token)
        .await;
    assert_eq!(status, StatusCode::OK, "{cuts_before}");
    assert_eq!(
        cuts_before,
        json!({
            "outcome": "cuts",
            "run_id": Uuid::nil(),
            "cuts": [],
            "runs_left": 3,
            "fresh": false,
        }),
        "a deck too small to cut from"
    );

    let picked = [
        pick(
            201,
            "Sol Ring",
            "Add {C}{C}",
            "The deck has no fast mana, and this gets its bigger spells out early.",
        ),
        pick(
            202,
            "Arcane Signet",
            "Add one mana of any color",
            "It comes down early and pays for the commander a turn sooner.",
        ),
        pick(
            204,
            "Thought Vessel",
            "You have no maximum hand size",
            "A full grip stays in hand through the long games this deck plays.",
        ),
        pick(
            206,
            "Skullclamp",
            "draw two cards",
            "Small creatures turn into fresh cards when they trade in combat.",
        ),
        pick(
            207,
            "Swiftfoot Boots",
            "hexproof and haste",
            "The commander attacks the turn it lands and is hard to answer.",
        ),
    ];
    let names: Vec<&str> = picked
        .iter()
        .map(|pick| pick["name"].as_str().unwrap())
        .collect();
    advisor.push(Scripted::Answer(
        json!({"plan": "Artifacts around a golem.", "adds": picked}),
    ));

    let (status, started) = app
        .post(&tune_adds_route(deck_id), json!(null), token)
        .await;
    assert_eq!(status, StatusCode::OK, "{started}");
    assert_eq!(started["outcome"], "running", "{started}");
    assert_eq!(started["runs_left"], 2, "{started}");
    let run_id: Uuid = started["run_id"].as_str().unwrap().parse().unwrap();

    let mut run = Value::Null;
    for _ in 0..400 {
        let (status, read) = app.get(&tune_run_route(run_id), token).await;
        assert_eq!(status, StatusCode::OK, "{read}");
        run = read;
        if run["state"] != "running" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let notes = notes(&pool, run_id).await;
    assert_eq!(run["state"], "done", "{run} {notes}");
    assert_eq!(run["cuts"], json!([]), "a run of adds cuts nothing");
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT s.id FROM unnest($1::text[]) WITH ORDINALITY AS n (name, place)
         JOIN scryfall_data s ON s.name = n.name ORDER BY n.place",
    )
    .bind(&names)
    .fetch_all(&pool)
    .await
    .unwrap();
    let adds = run["adds"].as_array().unwrap();
    let shown: Vec<&str> = adds
        .iter()
        .map(|add| add["scryfall_data_id"].as_str().unwrap())
        .collect();
    let wanted: Vec<String> = ids.iter().map(Uuid::to_string).collect();
    assert_eq!(shown, wanted, "five adds, in the model's order: {notes}");
    for (add, pick) in adds.iter().zip(&picked) {
        assert_eq!(add["reason"], pick["reason"], "{add}");
        assert_eq!(add.get("rated"), None, "not rated yet: {add}");
        assert_eq!(add.get("verdict"), None, "not rated yet: {add}");
    }
    let requests = advisor.requests();
    assert_eq!(requests.len(), 1, "one call, and no check of any pick");
    assert!(
        requests[0].user.contains(COMMANDER),
        "the prompt names the commander"
    );

    let (status, body) = app
        .post(
            &tune_run_ratings_route(run_id),
            json!({"scryfall_data_id": ids[0], "verdict": "up"}),
            token,
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    for (id, action) in [(ids[0], "add"), (ids[1], "skip")] {
        let (status, body) = app
            .post(
                &tune_run_events_route(run_id),
                json!({"scryfall_data_id": id, "action": action}),
                token,
            )
            .await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{action}: {body}");
    }
    let (status, body) = app
        .post(
            &tune_run_events_route(run_id),
            json!({"scryfall_data_id": commander_id, "action": "add"}),
            token,
        )
        .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "a card the run never showed: {body}"
    );
    let events: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT scryfall_data_id, action FROM tune_events WHERE run_id = $1 ORDER BY action",
    )
    .bind(run_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        events,
        [(ids[0], "add".to_owned()), (ids[1], "skip".to_owned())]
    );

    let (status, rated) = app.get(&tune_run_route(run_id), token).await;
    assert_eq!(status, StatusCode::OK, "{rated}");
    assert_eq!(rated["adds"][0]["rated"], true, "{rated}");
    assert_eq!(rated["adds"][0]["verdict"], "up", "{rated}");
    assert_eq!(rated["adds"][1].get("rated"), None, "{rated}");
    let mut unrated = rated.clone();
    let first = unrated["adds"][0].as_object_mut().unwrap();
    first.remove("rated");
    first.remove("verdict");
    assert_eq!(unrated, run, "a rating changes nothing else in the run");

    let (status, again) = app
        .post(&tune_adds_route(deck_id), json!(null), token)
        .await;
    assert_eq!(status, StatusCode::OK, "{again}");
    assert_eq!(
        again,
        json!({"outcome": "running", "run_id": run_id, "runs_left": 2}),
        "the saved run is named, not run again"
    );
    assert_eq!(advisor.requests().len(), 1, "a saved answer asks nothing");

    let (status, cuts_after) = app
        .post(&tune_cuts_route(deck_id), json!(null), token)
        .await;
    assert_eq!(status, StatusCode::OK, "{cuts_after}");
    let mut expected = cuts_before;
    expected["runs_left"] = json!(2);
    assert_eq!(
        cuts_after, expected,
        "Cuts answers as it did before the run of adds, one of the day's runs used"
    );
}
