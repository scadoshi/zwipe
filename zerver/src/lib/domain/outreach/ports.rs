//! The outreach repository port.

use std::future::Future;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::domain::outreach::models::campaign::{Campaign, Recipient, SendStatus};
use crate::domain::outreach::models::verify_again::{self, UnusedLinks};

/// A database failure in an outreach operation.
#[derive(Debug, thiserror::Error)]
pub enum OutreachError {
    /// The query failed.
    #[error(transparent)]
    Database(#[from] anyhow::Error),
}

/// Where opt-outs and campaign sends are kept.
pub trait OutreachRepository: Clone + Send + Sync + 'static {
    /// Records that `user_id` wants no outreach email. Idempotent, and a no-op for an account that
    /// no longer exists.
    fn opt_out(&self, user_id: Uuid) -> impl Future<Output = Result<(), OutreachError>> + Send;

    /// The accounts `campaign` can go to with at least `min_swipes` lifetime swipes, most swipes
    /// first: verified, not locked, not opted out, and with no pending or sent row for it. Each
    /// carries its top percent by swipes among every account, an account with no counters
    /// counting as zero swipes and tied accounts sharing the best rank.
    fn fetch_recipients(
        &self,
        campaign: &Campaign,
        min_swipes: u64,
    ) -> impl Future<Output = Result<Vec<Recipient>, OutreachError>> + Send;

    /// The accounts `campaign` can send a new verification link, oldest sign-up first: not
    /// verified, not locked, with no pending or sent row for it, and signed up or sent a
    /// verification link at or after `since` and before `until`. An account whose send failed is
    /// included whatever its link's date, since the failed try replaced the link that got it
    /// picked. An opted-out account is included.
    fn fetch_unverified_since(
        &self,
        campaign: &Campaign,
        since: DateTime<Utc>,
        until: DateTime<Utc>,
    ) -> impl Future<Output = Result<Vec<verify_again::Recipient>, OutreachError>> + Send;

    /// Counts the email change and password reset links made at or after `since` and not used.
    fn count_unused_links_since(
        &self,
        since: DateTime<Utc>,
    ) -> impl Future<Output = Result<UnusedLinks, OutreachError>> + Send;

    /// Claims `user_id` for `campaign` as pending, unless a pending or sent row holds it already.
    /// A failed row is claimed again. `true` when this call claimed it.
    fn claim_send(
        &self,
        campaign: &Campaign,
        user_id: Uuid,
    ) -> impl Future<Output = Result<bool, OutreachError>> + Send;

    /// Marks the claimed send `status`, stamping `sent_at` when it is [`SendStatus::Sent`].
    fn finish_send(
        &self,
        campaign: &Campaign,
        user_id: Uuid,
        status: SendStatus,
    ) -> impl Future<Output = Result<(), OutreachError>> + Send;
}
