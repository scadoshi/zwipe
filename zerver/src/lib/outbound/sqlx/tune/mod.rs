//! Tune repository: runs, their limits and what players did with each cut.

use sqlx::query;
use sqlx::types::Json;
use uuid::Uuid;
use zwipe_core::domain::card::scryfall_data::card_faces::CardFaces;
use zwipe_core::http::contracts::tune::{TuneAction, TuneRatingReason, TuneVerdict};

use crate::domain::tune::adds::candidates::{FILLER_DEPTH, PoolCard, Printing, RANKED_DEPTH};
use crate::domain::tune::models::{
    CheckedAnswer, Failure, KeyedRun, Limits, Note, Progress, RUN_LIMIT, RatedCut, Rating,
    Reservation, RunKey, RunState, RunToday, RunView, Stage, TokenUsage, UsedSoFar,
};
use crate::domain::tune::ports::TuneRepository;
use crate::outbound::sqlx::postgres::Postgres;

/// The first key of the advisory lock that takes an account's reservations one at a time. The
/// second key is a hash of the account's id.
const RESERVE_LOCK: i32 = 0x7475_6e65;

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
                        OR (status = 'pending'
                            AND created_at > now() - make_interval(secs => $2)))
               ) AS "runs_today!",
               (SELECT COALESCE(SUM(cost_micro_usd), 0)::BIGINT FROM tune_runs
                 WHERE created_at >= date_trunc('month', now() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'
               ) AS "month_micro_usd!""#,
        user_id,
        run_limit_secs(),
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
        Ok(row.map(|row| RunView {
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
            failure: row.answer.as_ref().and_then(|answer| answer.0.failure),
            cuts: row.answer.map_or_default(|answer| answer.0.cuts),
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
        failure: Option<Failure>,
    ) -> Result<(), anyhow::Error> {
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
        .execute(&self.pool)
        .await?;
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
            RESERVE_LOCK,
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
               AND r.answer @> jsonb_build_object(
                       'cuts', jsonb_build_array(jsonb_build_object('scryfall_data_id', $3::uuid::text)))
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
        // `place` counts every card a Commander deck may play, so it is taken before the
        // colors narrow the rows. Every output column is named with its nullability: none of
        // them reaches the reply through an outer join.
        let rows = query!(
            r#"
            WITH legal AS (
                SELECT DISTINCT ON (s.oracle_id)
                       s.id, s.name, s.oracle_id, s.mana_cost, s.cmc, s.type_line, s.oracle_text,
                       s.card_faces, s.color_identity, s.edhrec_rank, s.power, s.toughness,
                       s.loyalty
                FROM scryfall_data s
                WHERE s.legalities->>'commander' = 'legal'
                  AND s.edhrec_rank IS NOT NULL
                  AND s.layout NOT IN ('token', 'double_faced_token', 'art_series', 'emblem',
                                       'planar', 'scheme', 'vanguard', 'reversible_card')
                  AND s.set_type NOT IN ('token', 'memorabilia', 'funny', 'minigame', 'alchemy')
                  AND 'paper' = ANY (s.games)
                  AND coalesce(s.type_line, '') NOT LIKE 'Basic %'
                  AND coalesce(s.type_line, '') !~ '(Token|Conspiracy|Sticker|Attraction|Dungeon)'
                ORDER BY s.oracle_id, (s.lang = 'en') DESC, s.released_at DESC, s.id
            ),
            placed AS (
                SELECT legal.*, row_number() OVER (ORDER BY edhrec_rank, oracle_id) AS place
                FROM legal
            ),
            inside AS (
                SELECT placed.*, row_number() OVER (ORDER BY place) AS inside_place
                FROM placed
                WHERE color_identity <@ $1::text[]
            )
            SELECT id AS "id!", name AS "name!", mana_cost, cmc, type_line, oracle_text,
                   card_faces AS "card_faces?: Json<CardFaces>", power, toughness, loyalty,
                   edhrec_rank AS "rank!", place AS "place!",
                   (SELECT p.card_roles
                    FROM card_profiles p
                    JOIN scryfall_data s2 ON s2.id = p.scryfall_data_id
                    WHERE s2.oracle_id = inside.oracle_id
                      AND jsonb_typeof(p.card_roles) = 'array'
                    ORDER BY s2.id
                    LIMIT 1) AS "roles?: Json<Vec<String>>"
            FROM inside
            WHERE place <= $3
               OR inside_place <= $4
               OR lower(name) = ANY ($2::text[])
               OR lower(split_part(name, ' // ', 1)) = ANY ($2::text[])
            ORDER BY place
            "#,
            identity,
            names,
            i64::try_from(FILLER_DEPTH)?,
            i64::try_from(RANKED_DEPTH)?,
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|row| {
                let printing = Printing {
                    id: row.id,
                    name: row.name,
                    mana_cost: row.mana_cost,
                    mana_value: row.cmc.unwrap_or(0.0),
                    type_line: row.type_line,
                    oracle_text: row.oracle_text,
                    faces: row
                        .card_faces
                        .map(|faces| faces.0.to_vec())
                        .unwrap_or_default(),
                    power: row.power,
                    toughness: row.toughness,
                    loyalty: row.loyalty,
                    roles: row.roles.map(|roles| roles.0).unwrap_or_default(),
                    rank: row.rank,
                    place: usize::try_from(row.place)?,
                };
                Ok(PoolCard::from(printing))
            })
            .collect()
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
