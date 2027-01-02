//! Tune repository: runs, their limits and what players did with each cut.

pub mod pool;

use chrono::{DateTime, Datelike, Utc};
use sqlx::types::Json;
use sqlx::{query, query_scalar};
use uuid::Uuid;
use zwipe_core::http::contracts::tune::{TuneAction, TuneRatingReason, TuneVerdict};

use crate::domain::tune::adds::candidates::{
    FILLER_DEPTH, PoolCard, RANKED_DEPTH, SHOWN_REST_DAYS,
};
use crate::domain::tune::models::{
    CheckedAnswer, Failure, Feature, KeyedRun, Limits, Note, Progress, RUN_LIMIT, RatedCut, Rating,
    Reservation, RunKey, RunState, RunToday, RunView, Stage, TokenUsage, UsedSoFar,
};
use crate::domain::tune::pace::{self, DayReport, RUN_AT_WORK_MICRO_USD, Spend};
use crate::domain::tune::ports::TuneRepository;
use crate::outbound::sqlx::card::REMOVAL_TTL_DAYS;
use crate::outbound::sqlx::postgres::Postgres;
use crate::outbound::sqlx::tune::pool::Depths;

/// The advisory lock that takes every account's reservations one at a time, since each is held to
/// what all the runs before it cost. Only the reservation's own transaction holds it.
const RESERVE_LOCK: i64 = 0x7475_6e65;

/// The first key of the advisory lock that takes an account's requests for more runs one at a
/// time. The second key is a hash of the account's id.
const WANT_MORE_LOCK: i32 = 0x7475_6e65;

/// The kind a request for more runs is stored under in `user_events`: who asked and when, one
/// row an account a UTC day.
const WANT_MORE_KIND: &str = "tune_want_more";

/// How many of a day's runs on one deck [`TuneRepository::fetch_runs_today`] returns: more than
/// an account's daily runs ever come to on one deck.
const RUNS_TODAY_READ: i64 = 8;

/// A token count or a progress count as its column stores it.
fn stored(count: u32) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}

/// A stored progress count as the domain holds it.
fn counted(count: i32) -> u32 {
    u32::try_from(count).unwrap_or(0)
}

/// The verdict stored as `name`. A name that is neither verdict reads as none, with a warning.
fn stored_verdict(name: &str) -> Option<TuneVerdict> {
    let verdict = [TuneVerdict::Up, TuneVerdict::Down]
        .into_iter()
        .find(|verdict| verdict.as_str() == name);
    if verdict.is_none() {
        tracing::warn!(
            verdict = name,
            "a stored tune rating has an unknown verdict"
        );
    }
    verdict
}

/// How long a run may stay pending, in seconds, as the queries take it.
fn run_limit_secs() -> f64 {
    RUN_LIMIT.as_secs_f64()
}

/// Gives run `run_id` its own tokens and cost in the app's usage, on `executor`, in place of what
/// it was held at. The row is there even when the run's account was deleted while it worked.
async fn count_usage<'c, E>(
    executor: E,
    run_id: Uuid,
    usage: TokenUsage,
    cost_micro_usd: i64,
) -> Result<(), sqlx::Error>
where
    E: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    query!(
        "UPDATE workshop_usage
         SET tokens_in = $2, tokens_out = $3, cost_micro_usd = $4
         WHERE run_id = $1",
        run_id,
        stored(usage.tokens_in),
        stored(usage.tokens_out),
        cost_micro_usd,
    )
    .execute(executor)
    .await?;
    Ok(())
}

/// What `user_id` has run on the UTC day of `now`, and what every run cost that day and month, on
/// `executor`. The cost is read from `workshop_usage`, which names no account, so runs of accounts
/// since deleted count. A run still at work counts as [`RUN_AT_WORK_MICRO_USD`].
async fn used<'c, E>(
    executor: E,
    user_id: Uuid,
    now: DateTime<Utc>,
) -> Result<UsedSoFar, sqlx::Error>
where
    E: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    let row = query!(
        r#"SELECT
               (SELECT COUNT(*) FROM tune_runs
                 WHERE user_id = $1
                   AND created_at >= date_trunc('day', $3::timestamptz AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'
                   AND (status = 'ok'
                        OR (status = 'pending'
                            AND created_at > $3::timestamptz - make_interval(secs => $2)))
               ) AS "runs_today!",
               COALESCE(SUM(w.cost_micro_usd), 0)::BIGINT AS "month_micro_usd!",
               COALESCE(SUM(w.cost_micro_usd) FILTER (
                   WHERE w.created_at >= date_trunc('day', $3::timestamptz AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'
               ), 0)::BIGINT AS "day_micro_usd!"
           FROM workshop_usage w
           WHERE w.created_at >= date_trunc('month', $3::timestamptz AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'"#,
        user_id,
        run_limit_secs(),
        now,
    )
    .fetch_one(executor)
    .await?;
    Ok(UsedSoFar {
        runs_today: u32::try_from(row.runs_today).unwrap_or(u32::MAX),
        spend: Spend {
            day_micro_usd: row.day_micro_usd,
            month_micro_usd: row.month_micro_usd,
            days_left: pace::days_left(now.date_naive()),
            days_in_month: u32::from(now.date_naive().num_days_in_month()),
        },
    })
}

impl TuneRepository for Postgres {
    async fn fetch_used_at(
        &self,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<UsedSoFar, anyhow::Error> {
        Ok(used(&self.pool, user_id, now).await?)
    }

    async fn fetch_email_verified(&self, user_id: Uuid) -> Result<bool, anyhow::Error> {
        let row = query!(
            r#"SELECT EXISTS (
                   SELECT 1 FROM users WHERE id = $1 AND email_verified_at IS NOT NULL
               ) AS "verified!""#,
            user_id,
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(row.verified)
    }

    async fn fetch_day_report(&self, now: DateTime<Utc>) -> Result<DayReport, anyhow::Error> {
        let row = query!(
            r#"WITH day AS (
                   SELECT date_trunc('day', $1::timestamptz AT TIME ZONE 'UTC') AT TIME ZONE 'UTC' AS start
               )
               SELECT COALESCE(SUM(w.cost_micro_usd), 0)::BIGINT AS "month_micro_usd!",
                      COALESCE(SUM(w.cost_micro_usd)
                          FILTER (WHERE w.created_at >= (SELECT start FROM day)), 0)::BIGINT
                          AS "day_micro_usd!",
                      (SELECT COUNT(DISTINCT r.user_id) FROM tune_runs r
                        WHERE r.created_at >= (SELECT start FROM day)) AS "accounts!",
                      (SELECT COUNT(DISTINCT r.user_id) FROM tune_runs r
                        JOIN users u ON u.id = r.user_id
                        WHERE r.created_at >= (SELECT start FROM day)
                          AND u.created_at >= (SELECT start FROM day)) AS "new_accounts!"
               FROM workshop_usage w
               WHERE w.created_at >= date_trunc('month', $1::timestamptz AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'"#,
            now,
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(DayReport {
            spend: Spend {
                day_micro_usd: row.day_micro_usd,
                month_micro_usd: row.month_micro_usd,
                days_left: pace::days_left(now.date_naive()),
                days_in_month: u32::from(now.date_naive().num_days_in_month()),
            },
            accounts: row.accounts,
            new_accounts: row.new_accounts,
        })
    }

    async fn fetch_keyed_run(&self, key: &RunKey) -> Result<Option<KeyedRun>, anyhow::Error> {
        let row = query!(
            r#"SELECT id, status, answer AS "answer: Json<CheckedAnswer>"
               FROM tune_runs
               WHERE deck_id = $1 AND user_id = $2 AND feature = $3 AND deck_fingerprint = $4
                 AND prompt_version = $5 AND model = $6
                 AND ((status = 'ok' AND answer IS NOT NULL)
                      OR (status = 'pending' AND created_at > now() - make_interval(secs => $7)))
               ORDER BY created_at DESC
               LIMIT 1"#,
            key.deck_id,
            key.user_id,
            key.feature.as_str(),
            key.fingerprint,
            key.prompt_version,
            key.model,
            run_limit_secs(),
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|row| match row.answer {
            Some(answer) if row.status == "ok" => KeyedRun::Finished {
                id: row.id,
                answer: answer.0,
            },
            Some(_) | None => KeyedRun::Running { id: row.id },
        }))
    }

    async fn fetch_runs_today(&self, key: &RunKey) -> Result<Vec<RunToday>, anyhow::Error> {
        let rows = query!(
            r#"SELECT id, status, deck_fingerprint, answer AS "answer!: Json<CheckedAnswer>"
               FROM tune_runs
               WHERE deck_id = $1 AND user_id = $2 AND feature = $3
                 AND prompt_version = $4 AND model = $5
                 AND created_at >= date_trunc('day', now() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'
                 AND answer IS NOT NULL
                 AND (status = 'ok'
                      OR (status = 'pending' AND created_at > now() - make_interval(secs => $6)))
               ORDER BY created_at DESC
               LIMIT $7"#,
            key.deck_id,
            key.user_id,
            key.feature.as_str(),
            key.prompt_version,
            key.model,
            run_limit_secs(),
            RUNS_TODAY_READ,
        )
        .fetch_all(&self.pool)
        .await?;
        let runs = rows.into_iter().map(|row| RunToday {
            id: row.id,
            fingerprint: row.deck_fingerprint,
            state: if row.status == "ok" {
                RunState::Done
            } else {
                RunState::Running
            },
            cuts: row.answer.0.cuts,
            adds: row.answer.0.adds,
        });
        Ok(runs.collect())
    }

    async fn fetch_run(
        &self,
        user_id: Uuid,
        run_id: Uuid,
    ) -> Result<Option<RunView>, anyhow::Error> {
        let row = query!(
            r#"SELECT status, stage, candidates, checked, to_check, created_at,
                      answer AS "answer: Json<CheckedAnswer>",
                      (created_at <= now() - make_interval(secs => $3)) AS "over_age!"
               FROM tune_runs
               WHERE id = $1 AND user_id = $2"#,
            run_id,
            user_id,
            run_limit_secs(),
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|row| {
            let answer = row.answer.map_or_default(|answer| answer.0);
            RunView {
                state: match row.status.as_str() {
                    "ok" => RunState::Done,
                    "pending" if !row.over_age => RunState::Running,
                    _ => RunState::Failed,
                },
                progress: Progress {
                    stage: Stage::from_stored(&row.stage),
                    candidates: counted(row.candidates),
                    checked: counted(row.checked),
                    to_check: counted(row.to_check),
                },
                started_at: row.created_at,
                failure: answer.failure,
                cuts: answer.cuts,
                adds: answer.adds,
            }
        }))
    }

    async fn reserve_run_at(
        &self,
        run_id: Uuid,
        key: &RunKey,
        limits: Limits,
        now: DateTime<Utc>,
    ) -> Result<Reservation, anyhow::Error> {
        let mut tx = self.pool.begin().await?;
        query!("SELECT pg_advisory_xact_lock($1)", RESERVE_LOCK)
            .execute(&mut *tx)
            .await?;
        let at_work = query!(
            "SELECT id FROM tune_runs
             WHERE deck_id = $1 AND user_id = $2 AND feature = $3 AND deck_fingerprint = $4
               AND prompt_version = $5 AND model = $6
               AND status = 'pending' AND created_at > now() - make_interval(secs => $7)
             ORDER BY created_at DESC
             LIMIT 1",
            key.deck_id,
            key.user_id,
            key.feature.as_str(),
            key.fingerprint,
            key.prompt_version,
            key.model,
            run_limit_secs(),
        )
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(run) = at_work {
            return Ok(Reservation::AlreadyRunning(run.id));
        }
        let used = used(&mut *tx, key.user_id, now).await?;
        if used.paused(limits) {
            return Ok(Reservation::Paused);
        }
        if used.runs_left(limits) == 0 {
            return Ok(Reservation::NoRunsLeft);
        }
        query!(
            "WITH run AS (
                 INSERT INTO tune_runs
                     (id, user_id, deck_id, feature, deck_fingerprint, prompt_version, model,
                      status)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, 'pending')
                 RETURNING id, feature, model, created_at)
             INSERT INTO workshop_usage (run_id, feature, model, cost_micro_usd, created_at)
             SELECT id, feature, model, $8, created_at FROM run",
            run_id,
            key.user_id,
            key.deck_id,
            key.feature.as_str(),
            key.fingerprint,
            key.prompt_version,
            key.model,
            RUN_AT_WORK_MICRO_USD,
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Reservation::Reserved)
    }

    async fn save_progress(
        &self,
        run_id: Uuid,
        progress: Progress,
        answer: Option<&CheckedAnswer>,
    ) -> Result<(), anyhow::Error> {
        query!(
            "UPDATE tune_runs
             SET stage = CASE
                     WHEN array_position(ARRAY['reading', 'picking', 'checking'], $2)
                          > array_position(ARRAY['reading', 'picking', 'checking'], stage)
                     THEN $2 ELSE stage END,
                 candidates = GREATEST(candidates, $3),
                 checked = GREATEST(checked, $4),
                 to_check = GREATEST(to_check, $5),
                 answer = COALESCE($6, answer)
             WHERE id = $1 AND status = 'pending'",
            run_id,
            progress.stage.as_str(),
            stored(progress.candidates),
            stored(progress.checked),
            stored(progress.to_check),
            answer.map(Json) as _,
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn complete_run(
        &self,
        run_id: Uuid,
        usage: TokenUsage,
        cost_micro_usd: i64,
        answer: &CheckedAnswer,
    ) -> Result<(), anyhow::Error> {
        let mut tx = self.pool.begin().await?;
        count_usage(&mut *tx, run_id, usage, cost_micro_usd).await?;
        query!(
            "UPDATE tune_runs
             SET status = 'ok', tokens_in = $2, tokens_out = $3, cost_micro_usd = $4, answer = $5
             WHERE id = $1",
            run_id,
            stored(usage.tokens_in),
            stored(usage.tokens_out),
            cost_micro_usd,
            Json(answer) as _,
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn fail_run(
        &self,
        run_id: Uuid,
        usage: TokenUsage,
        cost_micro_usd: i64,
        failure: Option<Failure>,
    ) -> Result<(), anyhow::Error> {
        let mut tx = self.pool.begin().await?;
        count_usage(&mut *tx, run_id, usage, cost_micro_usd).await?;
        query!(
            "UPDATE tune_runs
             SET status = 'failed', tokens_in = $2, tokens_out = $3, cost_micro_usd = $4,
                 answer = CASE WHEN $5::text IS NULL THEN answer
                               ELSE jsonb_set(COALESCE(answer, '{}'::jsonb), '{failure}',
                                              to_jsonb($5::text)) END
             WHERE id = $1",
            run_id,
            stored(usage.tokens_in),
            stored(usage.tokens_out),
            cost_micro_usd,
            failure.map(Failure::as_str),
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn fail_pending_runs(&self) -> Result<u64, anyhow::Error> {
        let failed = query!("UPDATE tune_runs SET status = 'failed' WHERE status = 'pending'")
            .execute(&self.pool)
            .await?
            .rows_affected();
        Ok(failed)
    }

    async fn record_want_more(&self, user_id: Uuid) -> Result<bool, anyhow::Error> {
        let mut tx = self.pool.begin().await?;
        query!(
            "SELECT pg_advisory_xact_lock($1, hashtext($2))",
            WANT_MORE_LOCK,
            user_id.to_string(),
        )
        .execute(&mut *tx)
        .await?;
        let recorded = query!(
            "INSERT INTO user_events (user_id, kind)
             SELECT $1, $2
             WHERE NOT EXISTS (
                 SELECT 1 FROM user_events
                 WHERE user_id = $1 AND kind = $2
                   AND occurred_at >= date_trunc('day', now() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC')",
            user_id,
            WANT_MORE_KIND,
        )
        .execute(&mut *tx)
        .await?
        .rows_affected();
        tx.commit().await?;
        Ok(recorded > 0)
    }

    async fn fetch_wanted_more(&self, user_id: Uuid) -> Result<bool, anyhow::Error> {
        let row = query!(
            r#"SELECT EXISTS (
                   SELECT 1 FROM user_events
                   WHERE user_id = $1 AND kind = $2
                     AND occurred_at >= date_trunc('day', now() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'
               ) AS "wanted!""#,
            user_id,
            WANT_MORE_KIND,
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(row.wanted)
    }

    async fn record_event(
        &self,
        user_id: Uuid,
        run_id: Uuid,
        scryfall_data_id: Uuid,
        action: TuneAction,
    ) -> Result<bool, anyhow::Error> {
        let recorded = query!(
            "INSERT INTO tune_events (run_id, scryfall_data_id, action)
             SELECT r.id, $3::uuid, $4
             FROM tune_runs r
             WHERE r.id = $1 AND r.user_id = $2
               AND (r.answer @> jsonb_build_object(
                        'cuts', jsonb_build_array(jsonb_build_object('scryfall_data_id', $3::uuid::text)))
                    OR r.answer @> jsonb_build_object(
                        'adds', jsonb_build_array(jsonb_build_object('scryfall_data_id', $3::uuid::text))))",
            run_id,
            user_id,
            scryfall_data_id,
            action.as_str(),
        )
        .execute(&self.pool)
        .await?
        .rows_affected();
        Ok(recorded > 0)
    }

    async fn record_rating(
        &self,
        user_id: Uuid,
        run_id: Uuid,
        rating: &Rating,
    ) -> Result<bool, anyhow::Error> {
        let recorded = query!(
            "INSERT INTO tune_ratings (run_id, scryfall_data_id, verdict, reason, note)
             SELECT r.id, $3::uuid, $4, $5, $6
             FROM tune_runs r
             WHERE r.id = $1 AND r.user_id = $2
               AND ((r.answer @> jsonb_build_object(
                         'cuts', jsonb_build_array(jsonb_build_object('scryfall_data_id', $3::uuid::text)))
                     AND $5::text IS DISTINCT FROM 'bad_in_deck')
                    OR (r.answer @> jsonb_build_object(
                         'adds', jsonb_build_array(jsonb_build_object('scryfall_data_id', $3::uuid::text)))
                     AND $5::text IS DISTINCT FROM 'good_in_deck'))
             ON CONFLICT (run_id, scryfall_data_id) DO UPDATE
             SET verdict = EXCLUDED.verdict, reason = EXCLUDED.reason, note = EXCLUDED.note,
                 rated_at = now()",
            run_id,
            user_id,
            rating.scryfall_data_id,
            rating.verdict.as_str(),
            rating.reason.map(TuneRatingReason::as_str),
            rating.note.as_ref().map(Note::as_str),
        )
        .execute(&self.pool)
        .await?
        .rows_affected();
        Ok(recorded > 0)
    }

    async fn fetch_rated(&self, run_id: Uuid) -> Result<Vec<RatedCut>, anyhow::Error> {
        let rows = query!(
            "SELECT scryfall_data_id, verdict FROM tune_ratings WHERE run_id = $1",
            run_id,
        )
        .fetch_all(&self.pool)
        .await?;
        let rated = rows.into_iter().map(|row| RatedCut {
            scryfall_data_id: row.scryfall_data_id,
            verdict: stored_verdict(&row.verdict),
        });
        Ok(rated.collect())
    }

    async fn fetch_add_pool(
        &self,
        identity: &[String],
        names: &[String],
    ) -> Result<Vec<PoolCard>, anyhow::Error> {
        let placed = self
            .add_pool
            .get_or_load(pool::LIFETIME, || pool::fetch_placed(&self.pool))
            .await?;
        let depths = Depths {
            filler: FILLER_DEPTH,
            ranked: RANKED_DEPTH,
        };
        Ok(pool::within(&placed, identity, names, depths))
    }

    async fn warm_add_pool(&self) -> Result<(), anyhow::Error> {
        self.add_pool
            .get_or_load(pool::LIFETIME, || pool::fetch_placed(&self.pool))
            .await?;
        Ok(())
    }

    async fn fetch_shown_adds(
        &self,
        user_id: Uuid,
        deck_id: Uuid,
    ) -> Result<Vec<String>, anyhow::Error> {
        let names = query_scalar!(
            r#"SELECT DISTINCT lower(shown.add ->> 'name') AS "name!"
               FROM tune_runs
               CROSS JOIN LATERAL jsonb_array_elements(answer -> 'adds') AS shown(add)
               WHERE deck_id = $1 AND user_id = $2 AND feature = $3 AND status = 'ok'
                 AND created_at > now() - make_interval(days => $4)
                 AND shown.add ->> 'name' IS NOT NULL"#,
            deck_id,
            user_id,
            Feature::Adds.as_str(),
            SHOWN_REST_DAYS,
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(names)
    }

    async fn fetch_removed_cards(&self, deck_id: Uuid) -> Result<Vec<String>, anyhow::Error> {
        // A removal is stored by oracle id, so every printing's name of the card is held out.
        let names = query_scalar!(
            r#"SELECT DISTINCT lower(s.name) AS "name!"
               FROM deck_card_suppressions dcs
               JOIN scryfall_data s ON s.oracle_id = dcs.oracle_id
               WHERE dcs.deck_id = $1 AND dcs.source = 'removal'
                 AND dcs.suppressed_at > now() - make_interval(days => $2)"#,
            deck_id,
            REMOVAL_TTL_DAYS,
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_verdict_reads_back_and_an_unknown_one_reads_as_none() {
        assert_eq!(stored_verdict("up"), Some(TuneVerdict::Up));
        assert_eq!(stored_verdict("down"), Some(TuneVerdict::Down));
        for unknown in ["", "UP", "sideways"] {
            assert_eq!(stored_verdict(unknown), None, "{unknown:?}");
        }
    }
}
