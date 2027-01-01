//! Access repository: feature grants.

use std::num::NonZeroU32;

use chrono::{DateTime, Utc};
use sqlx::{query, query_as};
use uuid::Uuid;
use zwipe_core::domain::user::username::Username;

use crate::domain::access::models::{
    Feature, Grant, GrantFilter, GrantOutcome, HeldGrant, NewGrant, Source,
};
use crate::domain::access::ports::{AccessError, AccessRepository};
use crate::outbound::sqlx::postgres::Postgres;

/// A failed query as an [`AccessError`].
fn db(err: sqlx::Error) -> AccessError {
    AccessError::Database(err.into())
}

/// A `feature_grants` row.
struct GrantRow {
    id: Uuid,
    user_id: Uuid,
    feature: String,
    source: String,
    granted_at: DateTime<Utc>,
    expires_at: Option<DateTime<Utc>>,
    revoked_at: Option<DateTime<Utc>>,
    daily_runs: Option<i32>,
    note: Option<String>,
    external_ref: Option<String>,
}

impl From<GrantRow> for Grant {
    fn from(row: GrantRow) -> Self {
        Self {
            id: row.id,
            user_id: row.user_id,
            feature: Feature::from_stored(&row.feature),
            feature_name: row.feature,
            source: Source::ALL
                .into_iter()
                .find(|source| source.as_str() == row.source),
            granted_at: row.granted_at,
            expires_at: row.expires_at,
            revoked_at: row.revoked_at,
            daily_runs: row
                .daily_runs
                .and_then(|runs| u32::try_from(runs).ok())
                .and_then(NonZeroU32::new),
            note: row.note,
            external_ref: row.external_ref,
        }
    }
}

/// A grant's daily runs as its column stores them.
fn stored_runs(runs: Option<NonZeroU32>) -> Option<i32> {
    runs.map(|runs| i32::try_from(runs.get()).unwrap_or(i32::MAX))
}

impl AccessRepository for Postgres {
    async fn fetch_live_grant(
        &self,
        user_id: Uuid,
        feature: Feature,
    ) -> Result<Option<Grant>, AccessError> {
        let row = query_as!(
            GrantRow,
            "SELECT id, user_id, feature, source, granted_at, expires_at, revoked_at, daily_runs,
                    note, external_ref
             FROM feature_grants
             WHERE user_id = $1 AND feature = $2 AND revoked_at IS NULL
               AND (expires_at IS NULL OR expires_at > now())",
            user_id,
            feature.as_str(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        Ok(row.map(Grant::from))
    }

    async fn grant(&self, grant: &NewGrant) -> Result<GrantOutcome, AccessError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        query!(
            "UPDATE feature_grants SET revoked_at = now()
             WHERE user_id = $1 AND feature = $2 AND revoked_at IS NULL AND expires_at <= now()",
            grant.user_id,
            grant.feature.as_str(),
        )
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        let stored = query_as!(
            GrantRow,
            "INSERT INTO feature_grants
                 (id, user_id, feature, source, expires_at, daily_runs, note, external_ref)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             ON CONFLICT (user_id, feature) WHERE revoked_at IS NULL DO NOTHING
             RETURNING id, user_id, feature, source, granted_at, expires_at, revoked_at,
                       daily_runs, note, external_ref",
            Uuid::new_v4(),
            grant.user_id,
            grant.feature.as_str(),
            grant.source.as_str(),
            grant.expires_at,
            stored_runs(grant.daily_runs),
            grant.note,
            grant.external_ref,
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
        let outcome = if let Some(row) = stored {
            GrantOutcome::Granted(row.into())
        } else {
            let held = query_as!(
                GrantRow,
                "SELECT id, user_id, feature, source, granted_at, expires_at, revoked_at,
                        daily_runs, note, external_ref
                 FROM feature_grants
                 WHERE user_id = $1 AND feature = $2 AND revoked_at IS NULL",
                grant.user_id,
                grant.feature.as_str(),
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(db)?;
            GrantOutcome::AlreadyHeld(held.into())
        };
        tx.commit().await.map_err(db)?;
        Ok(outcome)
    }

    async fn revoke(&self, user_id: Uuid, feature: Feature) -> Result<Option<Grant>, AccessError> {
        let row = query_as!(
            GrantRow,
            "UPDATE feature_grants SET revoked_at = now()
             WHERE user_id = $1 AND feature = $2 AND revoked_at IS NULL
             RETURNING id, user_id, feature, source, granted_at, expires_at, revoked_at,
                       daily_runs, note, external_ref",
            user_id,
            feature.as_str(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        Ok(row.map(Grant::from))
    }

    async fn fetch_grants(&self, filter: GrantFilter) -> Result<Vec<HeldGrant>, AccessError> {
        let rows = query!(
            "SELECT u.username, g.id, g.user_id, g.feature, g.source, g.granted_at, g.expires_at,
                    g.revoked_at, g.daily_runs, g.note, g.external_ref
             FROM feature_grants g
             JOIN users u ON u.id = g.user_id
             WHERE ($1::TEXT IS NULL OR g.feature = $1)
               AND ($2::UUID IS NULL OR g.user_id = $2)
             ORDER BY g.granted_at DESC, g.id",
            filter.feature.map(Feature::as_str),
            filter.user_id,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|row| {
                let username = Username::new(&row.username)
                    .map_err(|e| AccessError::Database(anyhow::Error::new(e)))?;
                let grant = GrantRow {
                    id: row.id,
                    user_id: row.user_id,
                    feature: row.feature,
                    source: row.source,
                    granted_at: row.granted_at,
                    expires_at: row.expires_at,
                    revoked_at: row.revoked_at,
                    daily_runs: row.daily_runs,
                    note: row.note,
                    external_ref: row.external_ref,
                };
                Ok(HeldGrant {
                    username,
                    grant: grant.into(),
                })
            })
            .collect()
    }
}
