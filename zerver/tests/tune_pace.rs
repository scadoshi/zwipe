//! The free daily runs falling when a day's spending runs ahead, against the real run store and
//! on a fixed day: the number a status reads is the one a reservation is held to, a grant keeps
//! its own, and the owner is mailed once for each fall.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    clippy::arithmetic_side_effects,
    reason = "a test: helpers outside #[test] fns unwrap and add small numbers, and a panic is the failure report"
)]

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{DateTime, TimeZone, Utc};
use common::{CardFixture, TestApp, WORKSHOP_TEST_DOWN_FOR, WORKSHOP_TEST_MODEL, card, seed_cards};
use serde_json::json;
use sqlx::PgPool;
use tokio::task::JoinSet;
use uuid::Uuid;
use zwipe::domain::access::models::{Feature as AccessFeature, GrantOutcome, NewGrant, Source};
use zwipe::domain::email::models::{SendEmail, SendEmailError};
use zwipe::domain::email::ports::{EmailSender, SendEmailFuture};
use zwipe::domain::tune::models::{
    Audience, CutsOutcome, Feature, Limits, Reservation, RunKey, RunState, Settings, TokenUsage,
};
use zwipe::domain::tune::ports::{Checking, Efforts, Operator, TuneRepository};
use zwipe::domain::{access, deck, tune};
use zwipe::outbound::scripted_advisor::{Scripted, ScriptedAdvisor};
use zwipe::outbound::sqlx::postgres::Postgres;

const COMMANDER: &str = "Isshin, Two Heavens as One";

/// Where the owner's emails go.
const OWNER: &str = "owner@test.local";

/// A dollar, in millionths.
const DOLLAR: i64 = 1_000_000;

/// A Tune service over the test database.
type Tune = tune::services::Service<
    Postgres,
    deck::services::Service<Postgres, Postgres>,
    Postgres,
    access::services::Service<Postgres>,
>;

/// The fixed day: November 10th, with 21 days left in the month.
fn clock() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 10, 15, 0, 0).unwrap()
}

/// Three free runs a day and $21 a month, so on the fixed day a share is a dollar.
fn limits() -> Limits {
    Limits::new(3, 21)
}

/// An outbox that keeps each email, and refuses to send it when `broken`.
#[derive(Debug, Clone, Default)]
struct Outbox {
    tried: Arc<Mutex<Vec<SendEmail>>>,
    broken: bool,
}

impl EmailSender for Outbox {
    fn send_email(&self, email: SendEmail) -> SendEmailFuture<'_> {
        Box::pin(async move {
            self.tried.lock().unwrap().push(email);
            if self.broken {
                return Err(SendEmailError::Network(anyhow::anyhow!("no mail today")));
            }
            Ok(())
        })
    }
}

impl Outbox {
    fn subjects(&self) -> Vec<String> {
        let tried = self.tried.lock().unwrap();
        tried.iter().map(|email| email.subject.clone()).collect()
    }
}

/// A Tune open to everyone on the fixed day, asking `advisor` and telling `outbox`.
fn service(pool: &PgPool, advisor: &ScriptedAdvisor, outbox: &Outbox) -> Tune {
    let db = Postgres::from_pool(pool.clone());
    let settings = Settings {
        model: WORKSHOP_TEST_MODEL.to_owned(),
        checking: Checking {
            each_cut: false,
            model: WORKSHOP_TEST_MODEL.to_owned(),
        },
        limits: limits(),
        efforts: Efforts::default(),
        audience: Audience::Everyone,
        down_for: WORKSHOP_TEST_DOWN_FOR,
    };
    Tune::new(
        db.clone(),
        deck::services::Service::new(db.clone(), db.clone()),
        db.clone(),
        access::services::Service::new(db),
        Some(Arc::new(advisor.clone())),
        settings,
        None,
    )
    .with_clock(clock)
    .with_pace_alerts(Some(Operator {
        sender: Arc::new(outbox.clone()),
        address: OWNER.to_owned(),
    }))
}

/// Stores a finished run of `user_id`'s at `at`.
async fn ran(pool: &PgPool, user_id: Uuid, cost_micro_usd: i64, at: DateTime<Utc>) {
    store(pool, user_id, cost_micro_usd, at, "ok").await;
}

async fn store(pool: &PgPool, user_id: Uuid, cost: i64, at: DateTime<Utc>, status: &str) {
    sqlx::query(
        "WITH run AS ( \
           INSERT INTO tune_runs (id, user_id, feature, deck_fingerprint, prompt_version, model, \
             cost_micro_usd, status, created_at) \
           VALUES ($1, $2, 'cuts', 'f', 'cuts-0', 'm', $3, $5, $4) RETURNING *) \
         INSERT INTO workshop_usage (run_id, feature, model, cost_micro_usd, created_at) \
         SELECT id, feature, model, cost_micro_usd, created_at FROM run",
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(cost)
    .bind(at)
    .bind(status)
    .execute(pool)
    .await
    .unwrap();
}

/// A verified account made at `at`, as its token and id.
async fn account(app: &TestApp, username: &str, at: DateTime<Utc>) -> (String, Uuid) {
    let (token, user_id) = app.register_verified(username).await;
    let user_id: Uuid = user_id.parse().unwrap();
    sqlx::query("UPDATE users SET created_at = $2 WHERE id = $1")
        .bind(user_id)
        .bind(at)
        .execute(&app.pool)
        .await
        .unwrap();
    (token, user_id)
}

/// Gives `user_id` a grant with no daily number of its own.
async fn grant(pool: &PgPool, user_id: Uuid) {
    let outcome = access::services::Service::new(Postgres::from_pool(pool.clone()))
        .grant(&NewGrant {
            user_id,
            feature: AccessFeature::Tune,
            source: Source::Admin,
            expires_at: None,
            daily_runs: None,
            note: None,
            external_ref: None,
        })
        .await
        .unwrap();
    assert!(matches!(outcome, GrantOutcome::Granted(_)), "{outcome:?}");
}

/// A commander deck of `cards`, big enough to run on.
async fn deck_of(app: &TestApp, token: &str, cards: &[CardFixture]) -> Uuid {
    let deck_id = app.create_deck(token, "Two Heavens", "commander").await;
    for fixture in cards {
        if fixture.name() == COMMANDER {
            sqlx::query("UPDATE decks SET commander_id = $1 WHERE id = $2")
                .bind(fixture.id())
                .bind(deck_id)
                .execute(&app.pool)
                .await
                .unwrap();
            continue;
        }
        sqlx::query(
            "INSERT INTO deck_cards (deck_id, scryfall_data_id, oracle_id, quantity)
             VALUES ($1, $2, $3, 1)",
        )
        .bind(deck_id)
        .bind(fixture.id())
        .bind(fixture.oracle_id().unwrap())
        .execute(&app.pool)
        .await
        .unwrap();
    }
    deck_id
}

fn cards() -> Vec<CardFixture> {
    let mut cards = vec![
        card(COMMANDER)
            .mana_cost("{R}{W}{B}")
            .cmc(3.0)
            .type_line("Legendary Creature — Human Samurai"),
    ];
    cards.extend((1..=12).map(|n| {
        card(&format!("Spare Banner {n:02}"))
            .mana_cost("{9}")
            .cmc(9.0)
            .type_line("Artifact")
            .oracle_text("This does nothing.")
    }));
    cards
}

fn key(user_id: Uuid, deck_id: Uuid) -> RunKey {
    RunKey {
        user_id,
        deck_id,
        feature: Feature::Cuts,
        fingerprint: "fixed".to_owned(),
        prompt_version: "cuts-0",
        model: "m".to_owned(),
    }
}

/// Starts a run on `deck_id` and waits until the service has nothing left to do for it.
async fn run_to_the_end(tune: &Tune, advisor: &ScriptedAdvisor, user_id: Uuid, deck_id: Uuid) {
    // The proposal may be asked again when it names no cut, so there is an answer for each.
    for _ in 0..3 {
        advisor.push(Scripted::Answer(
            json!({"plan": "Attack with many creatures.", "cuts": []}),
        ));
    }
    let outcome = tune.cuts(user_id, deck_id).await.unwrap();
    let CutsOutcome::Running { run_id, .. } = outcome else {
        panic!("the run didn't start: {outcome:?}");
    };
    for _ in 0..200 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        let run = tune.run(user_id, run_id).await.unwrap();
        if run.run.state != RunState::Running {
            assert_eq!(run.run.state, RunState::Done, "a run ends as it would have");
            // The owner is told after the run is stored.
            tokio::time::sleep(Duration::from_millis(300)).await;
            return;
        }
    }
    panic!("the run never ended");
}

/// What the store holds for the month.
async fn spent(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT COALESCE(SUM(cost_micro_usd), 0)::BIGINT FROM workshop_usage")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn the_status_and_the_reservation_hold_to_the_same_lowered_number(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let cards = cards();
    seed_cards(&pool, &cards).await;
    let repo = Postgres::from_pool(pool.clone());
    let tune = service(&pool, &ScriptedAdvisor::new(), &Outbox::default());
    let (_, spender) = account(&app, "spender", clock()).await;
    let (fresh_token, fresh) = account(&app, "fresh", clock()).await;
    let (_, two_in) = account(&app, "twoin", clock()).await;
    let (granted_token, granted) = account(&app, "granted", clock()).await;
    grant(&pool, granted).await;
    let fresh_deck = deck_of(&app, &fresh_token, &cards).await;
    let granted_deck = deck_of(&app, &granted_token, &cards).await;
    let left = async |user_id: Uuid| tune.status(user_id).await.unwrap().runs_left;
    let reserve = async |user_id: Uuid, deck_id: Uuid, limits: Limits| {
        repo.reserve_run_at(Uuid::new_v4(), &key(user_id, deck_id), limits, clock())
            .await
            .unwrap()
    };

    // The last minute of the day before is not today's, and October is not this month's.
    let yesterday = Utc.with_ymd_and_hms(2026, 11, 9, 23, 59, 59).unwrap();
    let october = Utc.with_ymd_and_hms(2026, 10, 31, 23, 59, 59).unwrap();
    ran(&pool, spender, 9 * DOLLAR, october).await;
    ran(&pool, two_in, 0, clock()).await;
    ran(&pool, two_in, 0, clock()).await;
    // A failed run's cost counts toward the day's spending.
    store(&pool, spender, 2 * DOLLAR, clock(), "failed").await;
    let used = repo.fetch_used_at(spender, clock()).await.unwrap();
    assert_eq!(used.spend.day_micro_usd, 2 * DOLLAR);
    assert_eq!(used.spend.month_micro_usd, 2 * DOLLAR);
    assert_eq!(used.spend.days_left, 21);
    assert_eq!(left(fresh).await, 3, "two shares, not past them");
    assert_eq!(left(two_in).await, 1);

    store(&pool, spender, DOLLAR, clock(), "failed").await;
    assert_eq!(left(fresh).await, 1, "past two shares");
    assert_eq!(left(two_in).await, 0, "two used out of one reads none left");
    assert_eq!(left(granted).await, 3, "a grant keeps its number");
    assert_eq!(
        reserve(fresh, fresh_deck, limits()).await,
        Reservation::Reserved
    );
    assert_eq!(left(fresh).await, 0);
    assert_eq!(
        reserve(two_in, fresh_deck, limits()).await,
        Reservation::NoRunsLeft
    );

    store(&pool, spender, 2 * DOLLAR, clock(), "failed").await;
    let (_, late) = account(&app, "late", clock()).await;
    let status = tune.status(late).await.unwrap();
    assert_eq!((status.runs_left, status.paused), (0, false), "past four");
    assert_eq!(
        reserve(late, fresh_deck, limits()).await,
        Reservation::NoRunsLeft
    );
    assert_eq!(
        reserve(granted, granted_deck, limits().for_grant()).await,
        Reservation::Reserved
    );

    // A day's spending is its own: the same dollars a day earlier only make the share smaller.
    sqlx::query(
        "UPDATE workshop_usage SET created_at = $1 \
         WHERE run_id IN (SELECT id FROM tune_runs WHERE cost_micro_usd > 0 AND status = 'failed')",
    )
    .bind(yesterday)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(left(late).await, 3, "a new day starts even");
}

#[sqlx::test]
async fn the_owner_is_mailed_once_as_the_runs_fall_to_one_and_once_as_they_fall_to_none(
    pool: PgPool,
) {
    let app = TestApp::new(pool.clone());
    let cards = cards();
    seed_cards(&pool, &cards).await;
    let advisor = ScriptedAdvisor::new();
    let outbox = Outbox::default();
    let tune = service(&pool, &advisor, &outbox);
    let long_ago = Utc.with_ymd_and_hms(2026, 3, 1, 0, 0, 0).unwrap();
    let (_, old) = account(&app, "old", long_ago).await;
    let mut players = Vec::new();
    for name in ["first", "second", "third"] {
        let (token, user_id) = account(&app, name, clock()).await;
        players.push((user_id, deck_of(&app, &token, &cards).await));
    }
    let [first, second, third] = players[..] else {
        panic!("three players");
    };

    // Exactly two shares: the next run's own cost is what passes them.
    ran(&pool, old, 2 * DOLLAR, clock()).await;
    run_to_the_end(&tune, &advisor, first.0, first.1).await;
    assert_eq!(
        outbox.subjects(),
        ["Workshop: free runs are down to 1 today"]
    );
    {
        let tried = outbox.tried.lock().unwrap();
        let email = tried.first().unwrap();
        assert_eq!(email.to, OWNER);
        let text = email.text_body.clone().unwrap();
        for line in [
            "Spent today: $2.00",
            "Spent this month: $2.00 of $21.00",
            "Accounts that ran it today: 2",
            "Of those, made today: 1",
        ] {
            assert!(text.contains(line), "{line:?} in {text}");
        }
    }

    // Another run while the number stays at one mails nothing more.
    run_to_the_end(&tune, &advisor, second.0, second.1).await;
    assert_eq!(outbox.subjects().len(), 1, "one mail for one fall");

    // Exactly four shares, then one run past them.
    ran(&pool, old, 4 * DOLLAR - spent(&pool).await, clock()).await;
    run_to_the_end(&tune, &advisor, third.0, third.1).await;
    assert_eq!(
        outbox.subjects(),
        [
            "Workshop: free runs are down to 1 today",
            "Workshop: no more free runs today"
        ]
    );
    // A server started again after the falls has nothing new to say.
    let restarted_outbox = Outbox::default();
    let restarted = service(&pool, &advisor, &restarted_outbox);
    restarted.note_pace_at_start().await;
    let (token, granted) = account(&app, "granted", long_ago).await;
    grant(&pool, granted).await;
    let deck_id = deck_of(&app, &token, &cards).await;
    run_to_the_end(&restarted, &advisor, granted, deck_id).await;
    assert_eq!(restarted_outbox.subjects(), Vec::<String>::new());
}

#[sqlx::test]
async fn an_email_that_fails_to_send_leaves_the_run_finished(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let cards = cards();
    seed_cards(&pool, &cards).await;
    let advisor = ScriptedAdvisor::new();
    let outbox = Outbox {
        broken: true,
        ..Outbox::default()
    };
    let tune = service(&pool, &advisor, &outbox);
    let (token, user_id) = account(&app, "player", clock()).await;
    let deck_id = deck_of(&app, &token, &cards).await;
    ran(&pool, user_id, 2 * DOLLAR, clock()).await;
    run_to_the_end(&tune, &advisor, user_id, deck_id).await;
    assert_eq!(outbox.subjects().len(), 1, "it was tried");
}

/// `count` verified accounts made in the database alone, for a test that needs many.
async fn crowd(pool: &PgPool, count: i32) -> Vec<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO users (username, email, password_hash)
         SELECT 'crowd' || n, 'crowd' || n || '@test.local', 'x' FROM generate_series(1, $1) n
         RETURNING id",
    )
    .bind(count)
    .fetch_all(pool)
    .await
    .unwrap()
}

/// Asks for a run of `deck_id` for each of `players` at the same moment, and gives how many got
/// one.
async fn rush(pool: &PgPool, players: &[Uuid], deck_id: Uuid, now: DateTime<Utc>) -> usize {
    let limits = Limits::new(3, 50);
    let repo = Postgres::from_pool(pool.clone());
    let mut asking = JoinSet::new();
    for user_id in players.iter().copied() {
        let repo = repo.clone();
        asking.spawn(async move {
            repo.reserve_run_at(Uuid::new_v4(), &key(user_id, deck_id), limits, now)
                .await
                .unwrap()
        });
    }
    let answers = asking.join_all().await;
    let reserved = |answer: &&Reservation| matches!(answer, Reservation::Reserved);
    answers.iter().filter(reserved).count()
}

#[sqlx::test]
async fn two_hundred_runs_started_at_once_stop_at_the_same_line(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, spender) = account(&app, "spender", clock()).await;
    let deck_id = app.create_deck(&token, "Two Heavens", "commander").await;
    let players = crowd(&pool, 200).await;
    let repo = Postgres::from_pool(pool.clone());

    // $50 over December's 31 days: no runs past $6.2955 on the 1st, at six cents a run at work.
    let first = Utc.with_ymd_and_hms(2026, 12, 1, 15, 0, 0).unwrap();
    sqlx::query("ALTER TABLE tune_runs ALTER COLUMN created_at SET DEFAULT '2026-12-01 15:00+00'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(rush(&pool, &players, deck_id, first).await, 105);
    let used = repo.fetch_used_at(spender, first).await.unwrap();
    assert_eq!(used.spend.day_micro_usd, 6_300_000, "at work, in the day");
    assert_eq!(used.spend.month_micro_usd, 6_300_000, "and in the month");

    // Runs lost with their server cost something nobody knows, so they stay held at six cents.
    assert_eq!(repo.fail_pending_runs().await.unwrap(), 105);
    let later = Utc.with_ymd_and_hms(2026, 12, 1, 23, 0, 0).unwrap();
    let used = repo.fetch_used_at(spender, later).await.unwrap();
    assert_eq!(used.spend.month_micro_usd, 6_300_000);

    // A finished run counts what it cost.
    sqlx::query("UPDATE workshop_usage SET cost_micro_usd = 50000")
        .execute(&pool)
        .await
        .unwrap();
    let used = repo.fetch_used_at(spender, first).await.unwrap();
    assert_eq!(used.spend.month_micro_usd, 105 * 50_000);
    sqlx::query("DELETE FROM workshop_usage")
        .execute(&pool)
        .await
        .unwrap();

    // With a dollar left on the last day, only the cap stops them: 17 at six cents reach it.
    let last = Utc.with_ymd_and_hms(2026, 12, 31, 15, 0, 0).unwrap();
    sqlx::query("ALTER TABLE tune_runs ALTER COLUMN created_at SET DEFAULT '2026-12-31 15:00+00'")
        .execute(&pool)
        .await
        .unwrap();
    store(&pool, spender, 49 * DOLLAR, later, "ok").await;
    assert_eq!(rush(&pool, &players, deck_id, last).await, 17);
}

#[sqlx::test]
async fn a_deleted_account_takes_nothing_off_the_spend(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let cards = cards();
    seed_cards(&pool, &cards).await;
    let repo = Postgres::from_pool(pool.clone());
    let (token, leaver) = account(&app, "leaver", clock()).await;
    let (_, stayer) = account(&app, "stayer", clock()).await;
    let deck_id = deck_of(&app, &token, &cards).await;
    ran(&pool, leaver, DOLLAR, clock()).await;
    let at_work = Uuid::new_v4();
    sqlx::query("ALTER TABLE tune_runs ALTER COLUMN created_at SET DEFAULT '2026-11-10 12:00+00'")
        .execute(&pool)
        .await
        .unwrap();
    let reserved = repo
        .reserve_run_at(at_work, &key(leaver, deck_id), limits(), clock())
        .await
        .unwrap();
    assert_eq!(reserved, Reservation::Reserved);
    let spend = async || repo.fetch_used_at(stayer, clock()).await.unwrap().spend;
    let before = spend().await;
    assert_eq!(before.month_micro_usd, DOLLAR + 60_000);

    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(leaver)
        .execute(&pool)
        .await
        .unwrap();
    let runs: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tune_runs")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(runs, 0, "the account's runs go with it");
    assert_eq!(spend().await, before, "what they cost stays counted");

    // A run that ends after its account is gone still counts what it cost.
    repo.fail_run(at_work, TokenUsage::default(), 70_000, None)
        .await
        .unwrap();
    assert_eq!(spend().await.month_micro_usd, DOLLAR + 70_000);
    let report = repo.fetch_day_report(clock()).await.unwrap();
    assert_eq!(report.spend.month_micro_usd, DOLLAR + 70_000);
    assert_eq!(report.accounts, 0);
}
