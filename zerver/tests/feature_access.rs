//! Feature grants against the real database, and the `zerver-admin access` commands over them:
//! a grant is live until it runs out or is taken back, an account has one open grant of a
//! feature at most, history is kept, and a deleted account takes its grants along.
//!
//! Requires `DATABASE_URL` (dev's value works): `set -a; source zerver/.env`.

#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "a test: helpers outside #[test] fns unwrap, a panic is the failure report, and it adds an hour to now"
)]

mod common;

use std::num::NonZeroU32;

use chrono::{Duration, Utc};
use common::TestApp;
use sqlx::PgPool;
use uuid::Uuid;
use zwipe::domain::access::models::{
    Feature, Grant, GrantFilter, GrantOutcome, NewGrant, Source, Standing,
};
use zwipe::domain::access::ports::AccessService;
use zwipe::domain::{access, metrics};
use zwipe::inbound::admin;
use zwipe::outbound::sqlx::postgres::Postgres;
use zwipe::wiring::{Access, Metrics};
use zwipe_core::domain::Email;
use zwipe_core::domain::user::User;
use zwipe_core::domain::user::username::Username;

fn services(pool: &PgPool) -> (Access, Metrics) {
    let db = Postgres::from_pool(pool.clone());
    (
        access::services::Service::new(db.clone()),
        metrics::services::Service::new(db),
    )
}

/// A registered account's id.
async fn account(pool: &PgPool, username: &str) -> Uuid {
    let (_, user_id) = TestApp::new(pool.clone()).register(username).await;
    user_id.parse().unwrap()
}

/// A plain admin grant of Tune to `user_id`.
fn tune_grant(user_id: Uuid) -> NewGrant {
    NewGrant {
        user_id,
        feature: Feature::Tune,
        source: Source::Admin,
        expires_at: None,
        daily_runs: None,
        note: None,
        external_ref: None,
    }
}

fn granted(outcome: GrantOutcome) -> Grant {
    assert!(
        matches!(outcome, GrantOutcome::Granted(_)),
        "already held: {outcome:?}"
    );
    let (GrantOutcome::Granted(grant) | GrantOutcome::AlreadyHeld(grant)) = outcome;
    grant
}

/// Each stored grant of `user_id` as (id, revoked or not), oldest first.
async fn rows(pool: &PgPool, user_id: Uuid) -> Vec<(Uuid, bool)> {
    sqlx::query_as(
        "SELECT id, revoked_at IS NOT NULL FROM feature_grants WHERE user_id = $1 \
         ORDER BY granted_at, revoked_at NULLS LAST",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .unwrap()
}

/// How often `action` is in the admin action log for `user_id`.
async fn logged(pool: &PgPool, user_id: Uuid, action: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM admin_action_log WHERE account_id = $1 AND action = $2",
    )
    .bind(user_id)
    .bind(action)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test]
async fn a_grant_is_live_and_a_second_one_changes_nothing(pool: PgPool) {
    let (access, _) = services(&pool);
    let user_id = account(&pool, "holder").await;
    let other = account(&pool, "other").await;
    assert!(!access.holds(user_id, Feature::Tune).await.unwrap());

    let new = NewGrant {
        daily_runs: NonZeroU32::new(20),
        note: Some("beta tester".to_owned()),
        external_ref: Some("pay_123".to_owned()),
        source: Source::Payment,
        ..tune_grant(user_id)
    };
    let given = granted(access.grant(&new).await.unwrap());
    assert_eq!(given.user_id, user_id);
    assert_eq!(given.feature, Some(Feature::Tune));
    assert_eq!(given.source, Some(Source::Payment));
    assert_eq!(given.daily_runs, NonZeroU32::new(20));
    assert_eq!(given.note.as_deref(), Some("beta tester"));
    assert_eq!(given.external_ref.as_deref(), Some("pay_123"));
    assert_eq!(given.standing(Utc::now()), Standing::Live);

    assert!(access.holds(user_id, Feature::Tune).await.unwrap());
    assert_eq!(
        access
            .fetch_live_grant(user_id, Feature::Tune)
            .await
            .unwrap(),
        Some(given.clone())
    );
    assert!(
        !access.holds(other, Feature::Tune).await.unwrap(),
        "a grant is one account's"
    );

    let again = access.grant(&tune_grant(user_id)).await.unwrap();
    assert_eq!(
        again,
        GrantOutcome::AlreadyHeld(given.clone()),
        "the held grant keeps its terms"
    );
    assert_eq!(rows(&pool, user_id).await, [(given.id, false)]);
}

#[sqlx::test]
async fn a_grant_that_ran_out_is_not_live_and_a_new_one_closes_it(pool: PgPool) {
    let (access, _) = services(&pool);
    let user_id = account(&pool, "holder").await;
    let ahead = NewGrant {
        expires_at: Some(Utc::now() + Duration::hours(1)),
        ..tune_grant(user_id)
    };
    let given = granted(access.grant(&ahead).await.unwrap());
    assert!(
        access.holds(user_id, Feature::Tune).await.unwrap(),
        "live until its end"
    );

    sqlx::query("UPDATE feature_grants SET expires_at = now() - INTERVAL '1 second' WHERE id = $1")
        .bind(given.id)
        .execute(&pool)
        .await
        .unwrap();
    assert!(!access.holds(user_id, Feature::Tune).await.unwrap());
    let listed = access.fetch_grants(GrantFilter::default()).await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].grant.standing(Utc::now()), Standing::Expired);

    let fresh = granted(access.grant(&tune_grant(user_id)).await.unwrap());
    assert_ne!(fresh.id, given.id);
    assert!(access.holds(user_id, Feature::Tune).await.unwrap());
    assert_eq!(
        rows(&pool, user_id).await,
        [(given.id, true), (fresh.id, false)],
        "the grant that ran out is kept, closed"
    );
}

#[sqlx::test]
async fn a_revoked_grant_is_kept_and_the_account_can_be_granted_again(pool: PgPool) {
    let (access, _) = services(&pool);
    let user_id = account(&pool, "holder").await;
    assert_eq!(
        access.revoke(user_id, Feature::Tune).await.unwrap(),
        None,
        "nothing to take"
    );

    let first = granted(access.grant(&tune_grant(user_id)).await.unwrap());
    let revoked = access
        .revoke(user_id, Feature::Tune)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(revoked.id, first.id);
    assert_eq!(revoked.standing(Utc::now()), Standing::Revoked);
    assert!(!access.holds(user_id, Feature::Tune).await.unwrap());
    assert_eq!(access.revoke(user_id, Feature::Tune).await.unwrap(), None);

    let second = granted(access.grant(&tune_grant(user_id)).await.unwrap());
    assert_ne!(second.id, first.id);
    assert!(access.holds(user_id, Feature::Tune).await.unwrap());
    assert_eq!(
        rows(&pool, user_id).await,
        [(first.id, true), (second.id, false)]
    );
}

#[sqlx::test]
async fn two_grants_at_once_store_one(pool: PgPool) {
    let (access, _) = services(&pool);
    let user_id = account(&pool, "holder").await;
    let new = tune_grant(user_id);
    let (a, b) = tokio::join!(access.grant(&new), access.grant(&new));
    let outcomes = [a.unwrap(), b.unwrap()];
    let stored = outcomes
        .iter()
        .filter(|outcome| matches!(outcome, GrantOutcome::Granted(_)))
        .count();
    assert_eq!(stored, 1, "{outcomes:?}");
    assert_eq!(rows(&pool, user_id).await.len(), 1);
}

#[sqlx::test]
async fn a_deleted_account_takes_its_grants_along(pool: PgPool) {
    let (access, _) = services(&pool);
    let user_id = account(&pool, "leaver").await;
    let stayer = account(&pool, "stayer").await;
    granted(access.grant(&tune_grant(user_id)).await.unwrap());
    access
        .revoke(user_id, Feature::Tune)
        .await
        .unwrap()
        .unwrap();
    granted(access.grant(&tune_grant(user_id)).await.unwrap());
    granted(access.grant(&tune_grant(stayer)).await.unwrap());

    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(rows(&pool, user_id).await, []);
    assert_eq!(rows(&pool, stayer).await.len(), 1);
}

#[sqlx::test]
async fn the_list_is_newest_first_and_filters_by_feature_and_account(pool: PgPool) {
    let (access, _) = services(&pool);
    let first = account(&pool, "first").await;
    let second = account(&pool, "second").await;
    let old = granted(access.grant(&tune_grant(first)).await.unwrap());
    access.revoke(first, Feature::Tune).await.unwrap().unwrap();
    sqlx::query("UPDATE feature_grants SET granted_at = granted_at - INTERVAL '2 days'")
        .execute(&pool)
        .await
        .unwrap();
    let mid = granted(access.grant(&tune_grant(second)).await.unwrap());
    sqlx::query(
        "UPDATE feature_grants SET granted_at = granted_at - INTERVAL '1 day' WHERE id = $1",
    )
    .bind(mid.id)
    .execute(&pool)
    .await
    .unwrap();
    let new = granted(access.grant(&tune_grant(first)).await.unwrap());
    // A feature this build doesn't know still lists, under its stored name.
    sqlx::query(
        "INSERT INTO feature_grants (id, user_id, feature, source, granted_at) \
         VALUES ($1, $2, 'later', 'payment', now() - INTERVAL '3 days')",
    )
    .bind(Uuid::new_v4())
    .bind(second)
    .execute(&pool)
    .await
    .unwrap();

    let all = access.fetch_grants(GrantFilter::default()).await.unwrap();
    let ids: Vec<Uuid> = all.iter().map(|held| held.grant.id).collect();
    assert_eq!(ids.get(..3), Some(&[new.id, mid.id, old.id][..]));
    let names: Vec<&str> = all.iter().map(|held| &*held.username).collect();
    assert_eq!(names, ["first", "second", "first", "second"]);
    let unknown = all.last().unwrap();
    assert_eq!(
        (unknown.grant.feature, unknown.grant.feature_name.as_str()),
        (None, "later")
    );

    let tune = GrantFilter {
        feature: Some(Feature::Tune),
        user_id: None,
    };
    assert_eq!(access.fetch_grants(tune).await.unwrap().len(), 3);
    let firsts = GrantFilter {
        feature: None,
        user_id: Some(first),
    };
    let firsts = access.fetch_grants(firsts).await.unwrap();
    let ids: Vec<Uuid> = firsts.iter().map(|held| held.grant.id).collect();
    assert_eq!(ids, [new.id, old.id]);
    let both = GrantFilter {
        feature: Some(Feature::Tune),
        user_id: Some(second),
    };
    assert_eq!(access.fetch_grants(both).await.unwrap().len(), 1);
}

#[sqlx::test]
async fn the_table_refuses_a_bad_source_a_run_count_under_one_and_an_unknown_account(pool: PgPool) {
    let (access, _) = services(&pool);
    let user_id = account(&pool, "holder").await;
    for (source, daily_runs) in [("gift", Some(5)), ("admin", Some(0)), ("admin", Some(-3))] {
        let refused = sqlx::query(
            "INSERT INTO feature_grants (id, user_id, feature, source, daily_runs) \
             VALUES ($1, $2, 'tune', $3, $4)",
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(source)
        .bind(daily_runs)
        .execute(&pool)
        .await;
        assert!(refused.is_err(), "{source} {daily_runs:?}");
    }
    assert!(
        access.grant(&tune_grant(Uuid::new_v4())).await.is_err(),
        "no account, no grant"
    );
    assert_eq!(rows(&pool, user_id).await, []);
}

/// The account as `zerver-admin` holds it once found.
fn user(id: Uuid, username: &str) -> User {
    User {
        id,
        username: Username::new(username).unwrap(),
        email: Email::new(format!("{username}@test.local")).unwrap(),
        email_verified_at: None,
        hints_shown: std::collections::HashMap::new(),
        pending_email: None,
        pending_email_expires_at: None,
    }
}

#[sqlx::test]
async fn the_admin_grant_and_revoke_log_only_what_they_changed(pool: PgPool) {
    let (access, metrics) = services(&pool);
    let user_id = account(&pool, "holder").await;
    let holder = user(user_id, "holder");
    let new = NewGrant {
        daily_runs: NonZeroU32::new(20),
        ..tune_grant(user_id)
    };

    let none = admin::revoke_access(&access, &metrics, &holder, Feature::Tune)
        .await
        .unwrap();
    assert_eq!(none, None, "no grant to take");
    assert_eq!(logged(&pool, user_id, "access_revoke").await, 0);

    let given = granted(admin::grant_access(&access, &metrics, &new).await.unwrap());
    assert_eq!(given.source, Some(Source::Admin));
    assert_eq!(logged(&pool, user_id, "access_grant").await, 1);

    let again = admin::grant_access(&access, &metrics, &tune_grant(user_id))
        .await
        .unwrap();
    assert_eq!(again, GrantOutcome::AlreadyHeld(given.clone()));
    assert_eq!(
        logged(&pool, user_id, "access_grant").await,
        1,
        "a grant that changed nothing logs nothing"
    );

    let revoked = admin::revoke_access(&access, &metrics, &holder, Feature::Tune)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(revoked.id, given.id);
    assert!(revoked.revoked_at.is_some());
    assert_eq!(logged(&pool, user_id, "access_revoke").await, 1);
    assert!(!access.holds(user_id, Feature::Tune).await.unwrap());
}
