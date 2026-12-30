//! Tune's Adds through the real router, with a scripted advisor in place of the model, and the
//! run store where Adds and Cuts share it.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

mod common;

use common::TestApp;
use sqlx::PgPool;
use uuid::Uuid;
use zwipe::domain::tune::models::{
    CheckedAnswer, Feature, KeyedRun, Limits, Reservation, RunKey, TokenUsage,
};
use zwipe::domain::tune::ports::TuneRepository;
use zwipe::outbound::sqlx::postgres::Postgres;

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
