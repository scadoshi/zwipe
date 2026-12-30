//! Tune's Adds through the real router, with a scripted advisor in place of the model, and the
//! run store where Adds and Cuts share it.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

mod common;

use common::TestApp;
use sqlx::PgPool;
use uuid::Uuid;
use zwipe::domain::tune::models::{
    CheckedAnswer, CheckedCut, Feature, KeyedRun, Limits, Rating, Reservation, RunKey, TokenUsage,
};
use zwipe::domain::tune::ports::TuneRepository;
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
