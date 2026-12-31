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

use common::{TestApp, card, seed_cards};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;
use zwipe::domain::tune::adds;
use zwipe::domain::tune::models::{
    Audience, CheckedAnswer, CheckedCut, CutsOutcome, Feature, KeyedRun, Limits, Rating,
    Reservation, RunKey, RunState, RunView, Settings, TokenUsage,
};
use zwipe::domain::tune::ports::{Checking, Efforts, NoAnswer, TuneRepository};
use zwipe::domain::tune::services::Service;
use zwipe::domain::{access, deck};
use zwipe::outbound::scripted_advisor::{Scripted, ScriptedAdvisor};
use zwipe::outbound::sqlx::postgres::Postgres;
use zwipe_core::http::contracts::tune::{TuneAction, TuneVerdict};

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

/// Tune open to every account over a catalog of [`COLORLESS`] and [`RED`], asking `advisor`.
async fn tune(pool: &PgPool, advisor: &ScriptedAdvisor) -> Tune {
    let mut cards: Vec<_> = COLORLESS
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
    seed_cards(pool, &cards).await;
    sqlx::query("UPDATE scryfall_data SET games = '{paper}'")
        .execute(pool)
        .await
        .unwrap();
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
