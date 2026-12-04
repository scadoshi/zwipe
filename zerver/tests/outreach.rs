//! Outreach email: the unsubscribe route, who a campaign reaches, and sending each account a
//! campaign at most once.
//!
//! Requires `DATABASE_URL` (dev's value works): `set -a; source zerver/.env`.

mod common;

use axum::http::{Method, StatusCode};
use common::{FakeEmailSender, TEST_UNSUBSCRIBE_SECRET, TestApp};
use sqlx::PgPool;
use uuid::Uuid;
use zwipe::domain::email::models::{SendEmail, SendEmailError};
use zwipe::domain::email::ports::{EmailSender, SendEmailFuture};
use zwipe::domain::metrics;
use zwipe::domain::outreach::models::campaign::{Campaign, Recipient};
use zwipe::domain::outreach::models::feedback_ask::{self, UnsubscribeUrls};
use zwipe::domain::outreach::models::unsubscribe::{UnsubscribeLink, UnsubscribeSecret};
use zwipe::domain::outreach::services::{SendOutcome, Service, UnsubscribeError};
use zwipe::inbound::admin;
use zwipe::outbound::sqlx::postgres::Postgres;
use zwipe_core::http::paths::UNSUBSCRIBE_ROUTE;

#[expect(
    clippy::unwrap_used,
    reason = "a test helper: a failure fails the test"
)]
fn secret() -> UnsubscribeSecret {
    UnsubscribeSecret::new(TEST_UNSUBSCRIBE_SECRET).unwrap()
}

fn outreach(pool: &PgPool) -> Service<Postgres> {
    Service::new(Postgres::from_pool(pool.clone()), Some(secret()))
}

#[expect(
    clippy::unwrap_used,
    reason = "a test helper: a failure fails the test"
)]
fn campaign() -> Campaign {
    "feedback-test".parse().unwrap()
}

/// The route with `link`'s query.
fn route(link: &UnsubscribeLink) -> String {
    format!("{UNSUBSCRIBE_ROUTE}?{}", link.query())
}

#[expect(
    clippy::unwrap_used,
    reason = "a test helper: a failure fails the test"
)]
async fn opted_out(pool: &PgPool, user_id: Uuid) -> bool {
    sqlx::query_scalar::<_, bool>("SELECT EXISTS (SELECT 1 FROM email_opt_out WHERE user_id = $1)")
        .bind(user_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Gives `user_id` `swipes` lifetime swipes, split over two directions.
#[expect(
    clippy::unwrap_used,
    reason = "a test helper: a failure fails the test"
)]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "test swipe counts are small"
)]
async fn set_swipes(pool: &PgPool, user_id: Uuid, swipes: i64) {
    sqlx::query(
        "INSERT INTO user_lifetime_counters (user_id, swipes_right, swipes_left) VALUES ($1, $2, $3)
         ON CONFLICT (user_id) DO UPDATE SET swipes_right = $2, swipes_left = $3",
    )
    .bind(user_id)
    .bind(swipes / 2)
    .bind(swipes - swipes / 2)
    .execute(pool)
    .await
    .unwrap();
}

/// A verified account with `swipes` lifetime swipes, written straight to the database so a test
/// can make many without the register limit.
#[expect(
    clippy::unwrap_used,
    reason = "a test helper: a failure fails the test"
)]
async fn swiper(app: &TestApp, username: &str, swipes: i64) -> Uuid {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (username, email, password_hash, email_verified_at)
         VALUES ($1, $1 || '@test.local', 'not-a-hash', now()) RETURNING id",
    )
    .bind(username)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    set_swipes(&app.pool, id, swipes).await;
    id
}

fn usernames(recipients: &[Recipient]) -> Vec<String> {
    recipients.iter().map(|r| r.username.to_string()).collect()
}

fn urls() -> UnsubscribeUrls {
    UnsubscribeUrls {
        page: "http://localhost/unsubscribe/x/y".to_owned(),
        one_click: "http://localhost/api/email/unsubscribe?u=x&t=y".to_owned(),
    }
}

/// A sender whose every send fails with `error`.
#[derive(Debug)]
struct Refusing(fn() -> SendEmailError);

impl EmailSender for Refusing {
    fn send_email(&self, _email: SendEmail) -> SendEmailFuture<'_> {
        let error = (self.0)();
        Box::pin(async move { Err(error) })
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn a_valid_link_opts_the_account_out_once_and_again(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let id = swiper(&app, "unsubone", 10).await;
    let link = UnsubscribeLink::new(&secret(), id);

    let (status, _) = app.send(Method::POST, &route(&link), None, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(opted_out(&pool, id).await);

    let (status, _) = app.send(Method::POST, &route(&link), None, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "idempotent");
}

#[sqlx::test(migrations = "./migrations")]
async fn a_forged_or_partial_link_is_refused_and_changes_nothing(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let id = swiper(&app, "unsubtwo", 10).await;
    let other = swiper(&app, "unsubthree", 10).await;
    let forged = UnsubscribeLink {
        u: Some(id.to_string()),
        t: UnsubscribeLink::new(&secret(), other).t,
    };
    for path in [
        route(&forged),
        format!("{UNSUBSCRIBE_ROUTE}?u={id}"),
        UNSUBSCRIBE_ROUTE.to_owned(),
    ] {
        let (status, _) = app.send(Method::POST, &path, None, None).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{path}");
    }
    assert!(!opted_out(&pool, id).await);
}

#[sqlx::test(migrations = "./migrations")]
async fn opening_the_link_with_get_unsubscribes_no_one(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let id = swiper(&app, "unsubget", 10).await;
    let link = UnsubscribeLink::new(&secret(), id);
    let (status, _) = app.send(Method::GET, &route(&link), None, None).await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert!(!opted_out(&pool, id).await);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_server_with_no_secret_refuses_every_link(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let id = swiper(&app, "unsubnokey", 10).await;
    let service = Service::new(Postgres::from_pool(pool.clone()), None);
    let err = service
        .unsubscribe(&UnsubscribeLink::new(&secret(), id))
        .await
        .unwrap_err();
    assert!(matches!(err, UnsubscribeError::NotConfigured), "{err:?}");
    assert!(!opted_out(&pool, id).await);
}

#[sqlx::test(migrations = "./migrations")]
async fn an_unsubscribe_for_a_deleted_account_succeeds_and_stores_nothing(pool: PgPool) {
    let gone = Uuid::new_v4();
    outreach(&pool)
        .unsubscribe(&UnsubscribeLink::new(&secret(), gone))
        .await
        .unwrap();
    assert!(!opted_out(&pool, gone).await);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_campaign_reaches_only_verified_unlocked_heavy_swipers_still_subscribed(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let service = outreach(&pool);
    let most = swiper(&app, "heavyone", 5_000).await;
    let _second = swiper(&app, "heavytwo", 1_000).await;
    let _light = swiper(&app, "lightone", 999).await;
    let unverified = swiper(&app, "unverone", 2_000).await;
    sqlx::query("UPDATE users SET email_verified_at = NULL WHERE id = $1")
        .bind(unverified)
        .execute(&pool)
        .await
        .unwrap();
    let locked = swiper(&app, "lockedone", 2_000).await;
    sqlx::query("UPDATE users SET locked_at = now() WHERE id = $1")
        .bind(locked)
        .execute(&pool)
        .await
        .unwrap();
    let out = swiper(&app, "optedone", 2_000).await;
    service
        .unsubscribe(&UnsubscribeLink::new(&secret(), out))
        .await
        .unwrap();

    let recipients = service.fetch_recipients(&campaign(), 1_000).await.unwrap();
    assert_eq!(usernames(&recipients), ["heavyone", "heavytwo"]);
    let first = recipients.first().unwrap();
    assert_eq!(first.user_id, most);
    assert_eq!(first.swipes, 5_000);
    let percents: Vec<u64> = recipients.iter().map(|r| r.percent).collect();
    assert_eq!(
        percents,
        [17, 84],
        "ranked over all six accounts, recipients or not: 5,000 is rank 1 and 1,000 rank 5"
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn each_account_gets_a_campaign_once_and_a_refused_send_is_retried(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let service = outreach(&pool);
    let metrics = metrics::services::Service::new(Postgres::from_pool(pool.clone()));
    swiper(&app, "sendone", 3_000).await;
    swiper(&app, "sendtwo", 2_000).await;
    swiper(&app, "sendthree", 1_500).await;
    let recipients = service.fetch_recipients(&campaign(), 1_000).await.unwrap();
    let [one, two, three] = recipients.as_slice() else {
        panic!("three recipients: {recipients:?}");
    };
    let mail = FakeEmailSender::default();
    let email = |r: &Recipient| feedback_ask::compose(r, &urls(), "me@test.local");

    let sent = admin::send_feedback_ask(&service, &metrics, &mail, &campaign(), one, email(one))
        .await
        .unwrap();
    assert!(matches!(sent, SendOutcome::Sent), "{sent:?}");
    let again = admin::send_feedback_ask(&service, &metrics, &mail, &campaign(), one, email(one))
        .await
        .unwrap();
    assert!(matches!(again, SendOutcome::AlreadyClaimed), "{again:?}");
    assert_eq!(mail.count(), 1, "the second send never reached the sender");

    let refused = Refusing(|| SendEmailError::ApiError(422, "bad".to_owned()));
    let failed = service
        .send_once(&refused, &campaign(), two, email(two))
        .await
        .unwrap();
    assert!(matches!(failed, SendOutcome::Failed(_)), "{failed:?}");

    let broken = Refusing(|| SendEmailError::Network(anyhow::anyhow!("reset")));
    let unknown = service
        .send_once(&broken, &campaign(), three, email(three))
        .await
        .unwrap();
    assert!(matches!(unknown, SendOutcome::Unknown(_)), "{unknown:?}");

    let rerun = service.fetch_recipients(&campaign(), 1_000).await.unwrap();
    assert_eq!(
        usernames(&rerun),
        ["sendtwo"],
        "sent and maybe-sent are skipped, refused is retried"
    );
    let retried = service
        .send_once(&mail, &campaign(), two, email(two))
        .await
        .unwrap();
    assert!(matches!(retried, SendOutcome::Sent), "{retried:?}");

    let other: Campaign = "feedback-other".parse().unwrap();
    assert_eq!(
        service.fetch_recipients(&other, 1_000).await.unwrap().len(),
        3,
        "another campaign starts fresh"
    );

    let statuses: Vec<(String, bool)> = sqlx::query_as(
        "SELECT u.username, s.sent_at IS NOT NULL FROM email_campaign_send s
         JOIN users u ON u.id = s.user_id WHERE s.campaign = $1 ORDER BY u.username",
    )
    .bind(campaign().as_ref())
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        statuses,
        [
            ("sendone".to_owned(), true),
            ("sendthree".to_owned(), false),
            ("sendtwo".to_owned(), true),
        ]
    );
    let logged: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM admin_action_log WHERE action = 'feedback_ask' AND account_id = $1",
    )
    .bind(one.user_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        logged, 1,
        "one row for the send, none for the skipped rerun"
    );
}
