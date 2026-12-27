//! `zerver-admin verify-again`: who a new verification link goes to, that each account gets it
//! once with a link good for 7 days, and that listing them sends nothing.
//!
//! The last test runs the built binary with an empty environment but for the database, from a
//! directory with no `.env`. Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "a test: helpers outside #[test] fns unwrap, dates are subtracted, and a panic is the failure report"
)]

mod common;

use std::process::Command;
use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use common::{FakeEmailSender, TEST_JWT_SECRET};
use sqlx::{ConnectOptions, PgPool};
use uuid::Uuid;
use zwipe::domain::auth::models::access_token::JwtSecret;
use zwipe::domain::auth::ports::AuthService;
use zwipe::domain::auth::requests::verify_email::VerifyEmail;
use zwipe::domain::email::models::{SendEmail, SendEmailError};
use zwipe::domain::email::ports::{EmailSender, SendEmailFuture};
use zwipe::domain::outreach::models::campaign::Campaign;
use zwipe::domain::outreach::models::verify_again::UnusedLinks;
use zwipe::domain::outreach::services::SendOutcome;
use zwipe::domain::{auth, metrics, outreach};
use zwipe::inbound::admin::{self, VerifyAgainOutcome, VerifyAgainSkip};
use zwipe::outbound::sqlx::postgres::Postgres;
use zwipe::wiring::{Auth, Metrics, Outreach};
use zwipe_core::domain::Email;

/// The instant the tests ask about.
const SINCE: &str = "2026-12-18T21:40:00-08:00";

/// The instant links worked again, in the tests.
const UNTIL: &str = "2026-12-26T12:00:00-08:00";

fn since() -> DateTime<Utc> {
    SINCE.parse().unwrap()
}

fn until() -> DateTime<Utc> {
    UNTIL.parse().unwrap()
}

fn campaign() -> Campaign {
    "verify-test".parse().unwrap()
}

/// The services the command runs through, mailing into a fake sender.
struct Services {
    auth: Auth,
    metrics: Metrics,
    outreach: Outreach,
    mail: FakeEmailSender,
}

impl Services {
    fn new(pool: &PgPool) -> Self {
        let db = Postgres::from_pool(pool.clone());
        let mail = FakeEmailSender::default();
        Self {
            auth: auth::services::Service::new(
                db.clone(),
                db.clone(),
                Arc::new(mail.clone()),
                JwtSecret::new(TEST_JWT_SECRET).unwrap(),
                Duration::hours(24),
                "http://localhost".to_owned(),
                "support@zwipe.net".to_owned(),
            ),
            metrics: metrics::services::Service::new(db.clone()),
            outreach: outreach::services::Service::new(db, None),
            mail,
        }
    }

    async fn listed(&self) -> Vec<String> {
        self.outreach
            .fetch_unverified_since(&campaign(), since(), until())
            .await
            .unwrap()
            .iter()
            .map(|r| r.username.to_string())
            .collect()
    }

    async fn send_with(&self, sender: &dyn EmailSender, user_id: Uuid) -> VerifyAgainOutcome {
        admin::verify_again(
            &self.auth,
            &self.outreach,
            &self.metrics,
            sender,
            &campaign(),
            user_id,
            &Email::new("support@zwipe.net").unwrap(),
        )
        .await
        .unwrap()
    }

    async fn send(&self, user_id: Uuid) -> VerifyAgainOutcome {
        self.send_with(&self.mail, user_id).await
    }
}

/// A sender whose every send fails with this error.
#[derive(Debug)]
struct Refusing(fn() -> SendEmailError);

impl EmailSender for Refusing {
    fn send_email(&self, _email: SendEmail) -> SendEmailFuture<'_> {
        let error = (self.0)();
        Box::pin(async move { Err(error) })
    }
}

/// A well-formed hash of no password: reading an account back refuses anything else.
const PASSWORD_HASH: &str =
    "$argon2id$v=19$m=19456,t=2,p=1$bWFkZXVwc2FsdA$bWFkZXVwaGFzaG1hZGV1cGhhc2htYWRldXBoYXNoMTI";

/// An unverified, unlocked account that signed up at `signed_up`.
async fn account(pool: &PgPool, username: &str, signed_up: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO users (username, email, password_hash, created_at)
         VALUES ($1, $1 || '@test.local', $3, $2::timestamptz) RETURNING id",
    )
    .bind(username)
    .bind(signed_up)
    .bind(PASSWORD_HASH)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// Runs `sql` with `user_id` as `$1`.
async fn change(pool: &PgPool, sql: &'static str, user_id: Uuid) {
    sqlx::query(sql).bind(user_id).execute(pool).await.unwrap();
}

/// How many rows `sql` counts for `user_id`.
async fn count(pool: &PgPool, sql: &'static str, user_id: Uuid) -> i64 {
    sqlx::query_scalar(sql)
        .bind(user_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

const VERIFY: &str = "UPDATE users SET email_verified_at = now() WHERE id = $1";
const LOCK: &str = "UPDATE users SET locked_at = now() WHERE id = $1";
const AFTER: &str = "2026-12-20T00:00:00Z";
const BEFORE: &str = "2026-12-10T00:00:00Z";

/// How long `user_id`'s one verification link is good for, from when it was made.
async fn link_lifetime(pool: &PgPool, user_id: Uuid) -> Duration {
    let (made, expires): (DateTime<Utc>, DateTime<Utc>) = sqlx::query_as(
        "SELECT created_at, expires_at FROM email_verification_tokens WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await
    .unwrap();
    expires.signed_duration_since(made)
}

#[sqlx::test]
async fn an_account_that_signed_up_at_or_after_the_instant_is_picked(pool: PgPool) {
    account(&pool, "onthedot", SINCE).await;
    account(&pool, "later", AFTER).await;
    account(&pool, "justbefore", "2026-12-18T21:39:59-08:00").await;
    assert_eq!(Services::new(&pool).listed().await, ["onthedot", "later"]);
}

#[sqlx::test]
async fn an_older_account_is_picked_only_for_a_link_sent_since(pool: PgPool) {
    let resent = account(&pool, "resent", BEFORE).await;
    let stale = account(&pool, "stale", BEFORE).await;
    change(
        &pool,
        "INSERT INTO email_verification_tokens (user_id, token_hash, created_at, expires_at)
         VALUES ($1, 'resent', '2026-12-20T00:00:00Z', '2026-12-21T00:00:00Z')",
        resent,
    )
    .await;
    change(
        &pool,
        "INSERT INTO email_verification_tokens (user_id, token_hash, created_at, expires_at)
         VALUES ($1, 'stale', '2026-12-10T00:00:00Z', '2026-12-11T00:00:00Z')",
        stale,
    )
    .await;
    assert_eq!(Services::new(&pool).listed().await, ["resent"]);
}

#[sqlx::test]
async fn a_verified_account_is_not_picked(pool: PgPool) {
    change(&pool, VERIFY, account(&pool, "verified", AFTER).await).await;
    assert_eq!(Services::new(&pool).listed().await, Vec::<String>::new());
}

#[sqlx::test]
async fn a_locked_account_is_not_picked(pool: PgPool) {
    change(&pool, LOCK, account(&pool, "locked", AFTER).await).await;
    assert_eq!(Services::new(&pool).listed().await, Vec::<String>::new());
}

#[sqlx::test]
async fn an_opted_out_account_is_still_picked(pool: PgPool) {
    let id = account(&pool, "optedout", AFTER).await;
    change(&pool, "INSERT INTO email_opt_out (user_id) VALUES ($1)", id).await;
    assert_eq!(Services::new(&pool).listed().await, ["optedout"]);
}

#[sqlx::test]
async fn a_send_carries_a_working_link_and_records_what_a_single_resend_does(pool: PgPool) {
    let s = Services::new(&pool);
    let id = account(&pool, "sendone", AFTER).await;
    let old = s
        .auth
        .issue_verification_link(id, Duration::hours(24))
        .await
        .unwrap();

    let sent = s.send(id).await;
    assert!(
        matches!(sent, VerifyAgainOutcome::Send(SendOutcome::Sent)),
        "{sent:?}"
    );
    let token = s.mail.last_token("verify").unwrap();
    let email = s.mail.sent.lock().unwrap().pop().unwrap();
    assert_eq!(email.to, "sendone@test.local");
    assert_eq!(email.reply_to.as_deref(), Some("support@zwipe.net"));
    assert!(email.html_body.contains("Hi sendone"));
    assert!(!email.html_body.contains(&old), "a new link, not the old");
    assert_eq!(
        count(
            &pool,
            "SELECT COUNT(*) FROM user_audit_log WHERE user_id = $1 AND action = 'verification_email_sent'",
            id
        )
        .await,
        1
    );
    assert_eq!(
        count(
            &pool,
            "SELECT COUNT(*) FROM admin_action_log WHERE account_id = $1 AND action = 'resend_verification'",
            id
        )
        .await,
        1
    );

    let old_token = old.rsplit('/').next().unwrap().to_owned();
    assert!(
        s.auth
            .verify_email(&VerifyEmail { token: old_token })
            .await
            .is_err(),
        "the old link is replaced"
    );
    s.auth.verify_email(&VerifyEmail { token }).await.unwrap();
    assert_eq!(s.listed().await, Vec::<String>::new());
}

#[sqlx::test]
async fn a_rerun_sends_nothing_twice_and_leaves_the_sent_link_working(pool: PgPool) {
    let s = Services::new(&pool);
    let id = account(&pool, "sendone", AFTER).await;
    let _ = s.send(id).await;
    let token = s.mail.last_token("verify").unwrap();

    assert!(s.listed().await.is_empty(), "a rerun lists no one");
    let again = s.send(id).await;
    assert!(
        matches!(again, VerifyAgainOutcome::Send(SendOutcome::AlreadyClaimed)),
        "{again:?}"
    );
    assert_eq!(s.mail.count(), 1);
    s.auth.verify_email(&VerifyEmail { token }).await.unwrap();
}

#[sqlx::test]
async fn a_refused_send_is_retried_and_one_that_may_have_gone_is_not(pool: PgPool) {
    let s = Services::new(&pool);
    let refused = account(&pool, "refused", AFTER).await;
    let unknown = account(&pool, "unknown", AFTER).await;
    let no = Refusing(|| SendEmailError::ApiError(422, "bad".to_owned()));
    let outcome = s.send_with(&no, refused).await;
    assert!(
        matches!(outcome, VerifyAgainOutcome::Send(SendOutcome::Failed(_))),
        "{outcome:?}"
    );
    let broken = Refusing(|| SendEmailError::Network(anyhow::anyhow!("reset")));
    let outcome = s.send_with(&broken, unknown).await;
    assert!(
        matches!(outcome, VerifyAgainOutcome::Send(SendOutcome::Unknown(_))),
        "{outcome:?}"
    );
    assert_eq!(s.listed().await, ["refused"]);
}

#[sqlx::test]
async fn a_send_that_never_reached_the_provider_is_retried(pool: PgPool) {
    let s = Services::new(&pool);
    let unreached = account(&pool, "unreached", AFTER).await;
    let down = Refusing(|| SendEmailError::Unreachable(anyhow::anyhow!("connection refused")));
    let outcome = s.send_with(&down, unreached).await;
    assert!(
        matches!(outcome, VerifyAgainOutcome::Send(SendOutcome::Failed(_))),
        "{outcome:?}"
    );
    assert_eq!(s.listed().await, ["unreached"]);
}

#[sqlx::test]
async fn an_account_verified_locked_or_deleted_after_the_list_is_skipped(pool: PgPool) {
    let s = Services::new(&pool);
    for (name, sql, skip) in [
        ("verified", VERIFY, VerifyAgainSkip::Verified),
        ("locked", LOCK, VerifyAgainSkip::Locked),
        (
            "gone",
            "DELETE FROM users WHERE id = $1",
            VerifyAgainSkip::Gone,
        ),
    ] {
        let id = account(&pool, name, AFTER).await;
        assert_eq!(s.listed().await, [name]);
        change(&pool, sql, id).await;
        let outcome = s.send(id).await;
        assert!(
            matches!(&outcome, VerifyAgainOutcome::Skipped(why) if *why == skip),
            "{name}: {outcome:?}"
        );
    }
    assert_eq!(s.mail.count(), 0);
}

#[sqlx::test]
async fn the_link_lasts_seven_days_here_and_a_day_in_the_usual_email(pool: PgPool) {
    let s = Services::new(&pool);
    let id = account(&pool, "sendone", AFTER).await;
    let slack = Duration::minutes(1);

    s.auth
        .send_verification_email(id, "sendone@test.local")
        .await
        .unwrap();
    let usual = link_lifetime(&pool, id).await;
    assert!(
        (usual - Duration::hours(24)).abs() < slack,
        "a day: {usual}"
    );

    let _ = s.send(id).await;
    let here = link_lifetime(&pool, id).await;
    assert!((here - Duration::days(7)).abs() < slack, "7 days: {here}");
}

#[sqlx::test]
async fn unused_links_count_only_what_was_made_since_and_changes_still_waiting(pool: PgPool) {
    for (name, asked, expires) in [
        ("waiting", AFTER, "2099-01-01T00:00:00Z"),
        ("expired", AFTER, "2026-12-21T00:00:00Z"),
        ("older", BEFORE, "2099-01-01T00:00:00Z"),
    ] {
        let id = account(&pool, name, BEFORE).await;
        for sql in [
            "INSERT INTO email_change_requests (user_id, new_email, token_hash, created_at, expires_at)
             VALUES ($1, 'new@test.local', $2, $3::timestamptz, $4::timestamptz)",
            "INSERT INTO password_reset_tokens (user_id, token_hash, created_at, expires_at)
             VALUES ($1, $2, $3::timestamptz, $4::timestamptz)",
        ] {
            sqlx::query(sql)
                .bind(id)
                .bind(name)
                .bind(asked)
                .bind(expires)
                .execute(&pool)
                .await
                .unwrap();
        }
    }
    let unused = Services::new(&pool)
        .outreach
        .count_unused_links_since(since())
        .await
        .unwrap();
    assert_eq!(
        unused,
        UnusedLinks {
            email_changes: 1,
            password_resets: 2,
        },
        "an expired reset link was still never used"
    );
}

#[sqlx::test]
async fn a_list_without_confirm_sends_nothing_and_changes_nothing(pool: PgPool) {
    let id = account(&pool, "listed", AFTER).await;
    let dir = std::env::temp_dir().join("zerver-admin-verify-again-test");
    std::fs::create_dir_all(&dir).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zerver-admin"))
        .args([
            "verify-again",
            "--campaign",
            "verify-test",
            "--since",
            SINCE,
            "--until",
            UNTIL,
        ])
        .env_clear()
        .env(
            "DATABASE_URL",
            pool.connect_options().to_url_lossy().to_string(),
        )
        .current_dir(dir)
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    for part in [
        "listed  listed@test.local  signed up 2026-12-20",
        "0 email change(s) still waiting, 0 account(s) with an unused password reset link",
        "dry run: 1 account(s) would get",
    ] {
        assert!(out.contains(part), "{part:?} in {out}");
    }
    for sql in [
        "SELECT COUNT(*) FROM email_campaign_send WHERE user_id = $1",
        "SELECT COUNT(*) FROM email_verification_tokens WHERE user_id = $1",
        "SELECT COUNT(*) FROM admin_action_log WHERE account_id = $1",
    ] {
        assert_eq!(count(&pool, sql, id).await, 0, "{sql}");
    }
}

#[sqlx::test]
async fn an_account_that_signed_up_at_or_after_the_end_is_not_picked(pool: PgPool) {
    account(&pool, "justbefore", "2026-12-26T11:59:59-08:00").await;
    account(&pool, "ontheend", UNTIL).await;
    account(&pool, "later", "2026-12-27T00:00:00Z").await;
    assert_eq!(Services::new(&pool).listed().await, ["justbefore"]);
}

#[sqlx::test]
async fn an_older_account_sent_a_link_at_or_after_the_end_is_not_picked(pool: PgPool) {
    for (name, sent) in [
        ("justbefore", "2026-12-26T11:59:59-08:00"),
        ("ontheend", UNTIL),
    ] {
        let id = account(&pool, name, BEFORE).await;
        sqlx::query(
            "INSERT INTO email_verification_tokens (user_id, token_hash, created_at, expires_at)
             VALUES ($1, $2, $3::timestamptz, '2099-01-01T00:00:00Z')",
        )
        .bind(id)
        .bind(name)
        .bind(sent)
        .execute(&pool)
        .await
        .unwrap();
    }
    assert_eq!(Services::new(&pool).listed().await, ["justbefore"]);
}

/// A failed try replaces the link that got an older account picked with one made after the end.
#[sqlx::test]
async fn an_older_account_whose_send_was_refused_is_picked_again(pool: PgPool) {
    let s = Services::new(&pool);
    let id = account(&pool, "older", BEFORE).await;
    change(
        &pool,
        "INSERT INTO email_verification_tokens (user_id, token_hash, created_at, expires_at)
         VALUES ($1, 'older', '2026-12-20T00:00:00Z', '2026-12-21T00:00:00Z')",
        id,
    )
    .await;
    let no = Refusing(|| SendEmailError::ApiError(422, "bad".to_owned()));
    let _ = s.send_with(&no, id).await;
    change(
        &pool,
        "UPDATE email_verification_tokens SET created_at = '2026-12-27T00:00:00Z' WHERE user_id = $1",
        id,
    )
    .await;
    assert_eq!(s.listed().await, ["older"]);

    let retried = s.send(id).await;
    assert!(
        matches!(retried, VerifyAgainOutcome::Send(SendOutcome::Sent)),
        "{retried:?}"
    );
    assert_eq!(s.listed().await, Vec::<String>::new());
}

#[sqlx::test]
async fn an_end_at_or_before_the_start_is_refused(pool: PgPool) {
    account(&pool, "listed", AFTER).await;
    let dir = std::env::temp_dir().join("zerver-admin-verify-again-window-test");
    std::fs::create_dir_all(&dir).unwrap();
    for end in [SINCE, "2026-12-18T21:39:59-08:00"] {
        let output = Command::new(env!("CARGO_BIN_EXE_zerver-admin"))
            .args(["verify-again", "--campaign", "verify-test"])
            .args(["--since", SINCE, "--until", end])
            .env_clear()
            .env(
                "DATABASE_URL",
                pool.connect_options().to_url_lossy().to_string(),
            )
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(!output.status.success(), "{end}");
        assert!(output.stdout.is_empty(), "{end} lists no one");
        let err = String::from_utf8_lossy(&output.stderr);
        assert!(err.contains("--until must be after --since"), "{err}");
    }
}
