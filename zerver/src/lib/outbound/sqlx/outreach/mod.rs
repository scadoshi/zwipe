//! Outreach repository: email opt-outs and campaign sends.

use chrono::{DateTime, Utc};
use sqlx::query;
use uuid::Uuid;
use zwipe_core::domain::Email;
use zwipe_core::domain::user::username::Username;

use crate::domain::outreach::models::campaign::{Campaign, Recipient, SendStatus};
use crate::domain::outreach::models::feedback_ask;
use crate::domain::outreach::models::verify_again::{self, UnusedLinks};
use crate::domain::outreach::ports::{OutreachError, OutreachRepository};
use crate::outbound::sqlx::postgres::Postgres;

/// A failed query as an [`OutreachError`].
fn db(err: sqlx::Error) -> OutreachError {
    OutreachError::Database(err.into())
}

impl OutreachRepository for Postgres {
    async fn opt_out(&self, user_id: Uuid) -> Result<(), OutreachError> {
        query!(
            "INSERT INTO email_opt_out (user_id)
             SELECT id FROM users WHERE id = $1
             ON CONFLICT (user_id) DO NOTHING",
            user_id,
        )
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn fetch_recipients(
        &self,
        campaign: &Campaign,
        min_swipes: u64,
    ) -> Result<Vec<Recipient>, OutreachError> {
        let min_swipes = i64::try_from(min_swipes).unwrap_or(i64::MAX);
        let rows = query!(
            r#"WITH totals AS (
                   SELECT u.id,
                          COALESCE(c.swipes_right + c.swipes_left + c.swipes_up + c.swipes_down, 0)
                              AS swipes
                   FROM users u
                   LEFT JOIN user_lifetime_counters c ON c.user_id = u.id
               ),
               ranked AS (
                   SELECT id, swipes,
                          RANK() OVER (ORDER BY swipes DESC) AS rank,
                          COUNT(*) OVER () AS total
                   FROM totals
               )
               SELECT u.id, u.username, u.email,
                      r.swipes AS "swipes!", r.rank AS "rank!", r.total AS "total!"
               FROM ranked r
               JOIN users u ON u.id = r.id
               WHERE u.email_verified_at IS NOT NULL
                 AND u.locked_at IS NULL
                 AND r.swipes >= $2
                 AND NOT EXISTS (SELECT 1 FROM email_opt_out o WHERE o.user_id = u.id)
                 AND NOT EXISTS (
                     SELECT 1 FROM email_campaign_send s
                     WHERE s.campaign = $1 AND s.user_id = u.id AND s.status <> 'failed'
                 )
               ORDER BY r.swipes DESC, u.username"#,
            campaign.as_ref(),
            min_swipes,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        let mut recipients = Vec::with_capacity(rows.len());
        for row in rows {
            let username = Username::new(&row.username)
                .map_err(|e| OutreachError::Database(anyhow::anyhow!("stored username: {e}")))?;
            let email = Email::new(&row.email)
                .map_err(|e| OutreachError::Database(anyhow::anyhow!("stored email: {e}")))?;
            recipients.push(Recipient {
                user_id: row.id,
                username,
                email,
                swipes: u64::try_from(row.swipes).unwrap_or_default(),
                percent: feedback_ask::top_percent(
                    u64::try_from(row.rank).unwrap_or_default(),
                    u64::try_from(row.total).unwrap_or_default(),
                ),
            });
        }
        Ok(recipients)
    }

    async fn fetch_unverified_since(
        &self,
        campaign: &Campaign,
        since: DateTime<Utc>,
        until: DateTime<Utc>,
    ) -> Result<Vec<verify_again::Recipient>, OutreachError> {
        let rows = query!(
            r#"SELECT u.id, u.username, u.email, u.created_at
               FROM users u
               WHERE u.email_verified_at IS NULL
                 AND u.locked_at IS NULL
                 AND (
                     (u.created_at >= $2 AND u.created_at < $3)
                     OR EXISTS (
                         SELECT 1 FROM email_verification_tokens t
                         WHERE t.user_id = u.id AND t.created_at >= $2 AND t.created_at < $3
                     )
                     OR EXISTS (
                         SELECT 1 FROM email_campaign_send f
                         WHERE f.campaign = $1 AND f.user_id = u.id AND f.status = 'failed'
                     )
                 )
                 AND NOT EXISTS (
                     SELECT 1 FROM email_campaign_send s
                     WHERE s.campaign = $1 AND s.user_id = u.id AND s.status <> 'failed'
                 )
               ORDER BY u.created_at, u.username"#,
            campaign.as_ref(),
            since,
            until,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        let mut recipients = Vec::with_capacity(rows.len());
        for row in rows {
            let username = Username::new(&row.username)
                .map_err(|e| OutreachError::Database(anyhow::anyhow!("stored username: {e}")))?;
            let email = Email::new(&row.email)
                .map_err(|e| OutreachError::Database(anyhow::anyhow!("stored email: {e}")))?;
            recipients.push(verify_again::Recipient {
                user_id: row.id,
                username,
                email,
                signed_up_at: row.created_at,
            });
        }
        Ok(recipients)
    }

    async fn count_unused_links_since(
        &self,
        since: DateTime<Utc>,
    ) -> Result<UnusedLinks, OutreachError> {
        let counts = query!(
            r#"SELECT
                   (SELECT COUNT(*) FROM email_change_requests
                    WHERE created_at >= $1 AND expires_at > NOW()) AS "email_changes!",
                   (SELECT COUNT(DISTINCT user_id) FROM password_reset_tokens
                    WHERE created_at >= $1) AS "password_resets!""#,
            since,
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db)?;
        Ok(UnusedLinks {
            email_changes: counts.email_changes,
            password_resets: counts.password_resets,
        })
    }

    async fn claim_send(&self, campaign: &Campaign, user_id: Uuid) -> Result<bool, OutreachError> {
        let claimed = query!(
            "INSERT INTO email_campaign_send (campaign, user_id, status)
             VALUES ($1, $2, 'pending')
             ON CONFLICT (campaign, user_id) DO UPDATE
                 SET status = 'pending', claimed_at = NOW(), sent_at = NULL
                 WHERE email_campaign_send.status = 'failed'",
            campaign.as_ref(),
            user_id,
        )
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(claimed.rows_affected() == 1)
    }

    async fn finish_send(
        &self,
        campaign: &Campaign,
        user_id: Uuid,
        status: SendStatus,
    ) -> Result<(), OutreachError> {
        query!(
            "UPDATE email_campaign_send
             SET status = $3, sent_at = CASE WHEN $3 = 'sent' THEN NOW() END
             WHERE campaign = $1 AND user_id = $2",
            campaign.as_ref(),
            user_id,
            status.as_str(),
        )
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }
}
