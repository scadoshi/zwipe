//! Tune repository: runs, their limits and what players did with each cut.

use sqlx::query;
use sqlx::types::Json;
use uuid::Uuid;
use zwipe_core::http::contracts::tune::TuneAction;

use crate::domain::tune::models::{
    CheckedAnswer, Limits, Reservation, RunKey, SavedRun, TokenUsage, UsedSoFar,
};
use crate::domain::tune::ports::TuneRepository;
use crate::outbound::sqlx::postgres::Postgres;

/// The first key of the advisory lock that takes an account's reservations one at a time. The
/// second key is a hash of the account's id.
const RESERVE_LOCK: i32 = 0x7475_6e65;

/// A token count as its column stores it.
fn stored(tokens: u32) -> i32 {
    i32::try_from(tokens).unwrap_or(i32::MAX)
}

/// What `user_id` has run today and what every run cost this month, on `executor`.
async fn used<'c, E>(executor: E, user_id: Uuid) -> Result<UsedSoFar, sqlx::Error>
where
    E: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    let row = query!(
        r#"SELECT
               (SELECT COUNT(*) FROM tune_runs
                 WHERE user_id = $1
                   AND created_at >= date_trunc('day', now() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'
                   AND (status = 'ok'
                        OR (status = 'pending' AND created_at > now() - INTERVAL '2 minutes'))
               ) AS "runs_today!",
               (SELECT COALESCE(SUM(cost_micro_usd), 0)::BIGINT FROM tune_runs
                 WHERE created_at >= date_trunc('month', now() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'
               ) AS "month_micro_usd!""#,
        user_id,
    )
    .fetch_one(executor)
    .await?;
    Ok(UsedSoFar {
        runs_today: u32::try_from(row.runs_today).unwrap_or(u32::MAX),
        month_micro_usd: row.month_micro_usd,
    })
}

impl TuneRepository for Postgres {
    async fn fetch_used(&self, user_id: Uuid) -> Result<UsedSoFar, anyhow::Error> {
        Ok(used(&self.pool, user_id).await?)
    }

    async fn fetch_saved_run(&self, key: &RunKey) -> Result<Option<SavedRun>, anyhow::Error> {
        let row = query!(
            r#"SELECT id, answer AS "answer!: Json<CheckedAnswer>"
               FROM tune_runs
               WHERE deck_id = $1 AND user_id = $2 AND feature = $3 AND deck_fingerprint = $4
                 AND prompt_version = $5 AND model = $6
                 AND status = 'ok' AND answer IS NOT NULL
               ORDER BY created_at DESC
               LIMIT 1"#,
            key.deck_id,
            key.user_id,
            key.feature.as_str(),
            key.fingerprint,
            key.prompt_version,
            key.model,
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|row| SavedRun {
            id: row.id,
            answer: row.answer.0,
        }))
    }

    async fn reserve_run(
        &self,
        run_id: Uuid,
        key: &RunKey,
        limits: Limits,
    ) -> Result<Reservation, anyhow::Error> {
        let mut tx = self.pool.begin().await?;
        query!(
            "SELECT pg_advisory_xact_lock($1, hashtext($2))",
            RESERVE_LOCK,
            key.user_id.to_string(),
        )
        .execute(&mut *tx)
        .await?;
        let used = used(&mut *tx, key.user_id).await?;
        if used.paused(limits) {
            return Ok(Reservation::Paused);
        }
        if used.runs_left(limits) == 0 {
            return Ok(Reservation::NoRunsLeft);
        }
        query!(
            "INSERT INTO tune_runs
                 (id, user_id, deck_id, feature, deck_fingerprint, prompt_version, model, status)
             VALUES ($1, $2, $3, $4, $5, $6, $7, 'pending')",
            run_id,
            key.user_id,
            key.deck_id,
            key.feature.as_str(),
            key.fingerprint,
            key.prompt_version,
            key.model,
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Reservation::Reserved)
    }

    async fn complete_run(
        &self,
        run_id: Uuid,
        usage: TokenUsage,
        cost_micro_usd: i64,
        answer: &CheckedAnswer,
    ) -> Result<(), anyhow::Error> {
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
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn fail_run(
        &self,
        run_id: Uuid,
        usage: TokenUsage,
        cost_micro_usd: i64,
    ) -> Result<(), anyhow::Error> {
        query!(
            "UPDATE tune_runs
             SET status = 'failed', tokens_in = $2, tokens_out = $3, cost_micro_usd = $4
             WHERE id = $1",
            run_id,
            stored(usage.tokens_in),
            stored(usage.tokens_out),
            cost_micro_usd,
        )
        .execute(&self.pool)
        .await?;
        Ok(())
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
             WHERE r.id = $1 AND r.user_id = $2 AND r.status = 'ok'
               AND r.answer @> jsonb_build_object(
                       'cuts', jsonb_build_array(jsonb_build_object('scryfall_data_id', $3::uuid::text)))",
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
}
