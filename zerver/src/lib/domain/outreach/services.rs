//! The outreach service: unsubscribing by link, and sending a campaign email exactly once.

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::domain::email::models::{SendEmail, SendEmailError};
use crate::domain::email::ports::EmailSender;
use crate::domain::outreach::models::campaign::{Campaign, Recipient, SendStatus};
use crate::domain::outreach::models::unsubscribe::{UnsubscribeLink, UnsubscribeSecret};
use crate::domain::outreach::models::verify_again::{self, UnusedLinks};
use crate::domain::outreach::ports::{OutreachError, OutreachRepository};

/// Why an unsubscribe did not go through.
#[derive(Debug, thiserror::Error)]
pub enum UnsubscribeError {
    /// This server has no unsubscribe secret, so it cannot check any link.
    #[error("unsubscribe links can't be checked right now")]
    NotConfigured,
    /// The link is missing a part, or its tag does not match its account.
    #[error("this unsubscribe link is not valid")]
    InvalidLink,
    /// The opt-out failed to save.
    #[error(transparent)]
    Database(#[from] OutreachError),
}

/// How one campaign send ended.
#[derive(Debug)]
pub enum SendOutcome {
    /// The provider took it.
    Sent,
    /// A pending or sent row held the account already, so nothing went.
    AlreadyClaimed,
    /// The provider refused it; the row is failed and a rerun tries again.
    Failed(SendEmailError),
    /// The call to the provider broke off, so the email may have gone; the row stays pending and
    /// a rerun skips it.
    Unknown(SendEmailError),
}

/// Outreach over its repository, with the secret that checks unsubscribe links.
#[derive(Debug, Clone)]
pub struct Service<R> {
    repo: R,
    secret: Option<UnsubscribeSecret>,
}

impl<R: OutreachRepository> Service<R> {
    /// The service over `repo`; with no `secret` every unsubscribe answers
    /// [`UnsubscribeError::NotConfigured`].
    pub fn new(repo: R, secret: Option<UnsubscribeSecret>) -> Self {
        Self { repo, secret }
    }

    /// The secret that signs and checks unsubscribe links, if this server has one.
    #[must_use]
    pub fn secret(&self) -> Option<&UnsubscribeSecret> {
        self.secret.as_ref()
    }

    /// Stops outreach email for the account `link` names. Idempotent: a second unsubscribe, or
    /// one for an account since deleted, succeeds and changes nothing.
    ///
    /// # Errors
    ///
    /// [`UnsubscribeError::NotConfigured`] with no secret, [`UnsubscribeError::InvalidLink`] when
    /// the link does not verify, and [`UnsubscribeError::Database`] on a database failure.
    pub async fn unsubscribe(&self, link: &UnsubscribeLink) -> Result<(), UnsubscribeError> {
        let secret = self
            .secret
            .as_ref()
            .ok_or(UnsubscribeError::NotConfigured)?;
        let user_id = link.account(secret).ok_or(UnsubscribeError::InvalidLink)?;
        self.repo.opt_out(user_id).await?;
        tracing::info!(event = "email_opt_out", %user_id);
        Ok(())
    }

    /// The accounts `campaign` can go to with at least `min_swipes` lifetime swipes.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn fetch_recipients(
        &self,
        campaign: &Campaign,
        min_swipes: u64,
    ) -> Result<Vec<Recipient>, OutreachError> {
        self.repo.fetch_recipients(campaign, min_swipes).await
    }

    /// Sends `email` to `recipient` for `campaign` at most once: claims the row, sends, then marks
    /// it sent or failed. A send whose call broke off stays pending, since it may have gone.
    ///
    /// # Errors
    ///
    /// A database failure claiming or marking the row. A failure to mark after a send is an error
    /// too: the row stays pending, so a rerun still skips the account.
    pub async fn send_once(
        &self,
        sender: &dyn EmailSender,
        campaign: &Campaign,
        recipient: &Recipient,
        email: SendEmail,
    ) -> Result<SendOutcome, OutreachError> {
        if !self.claim(campaign, recipient.user_id).await? {
            return Ok(SendOutcome::AlreadyClaimed);
        }
        self.send_claimed(sender, campaign, recipient.user_id, email)
            .await
    }

    /// The accounts `campaign` can send a new verification link: see
    /// [`OutreachRepository::fetch_unverified_since`].
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn fetch_unverified_since(
        &self,
        campaign: &Campaign,
        since: DateTime<Utc>,
        until: DateTime<Utc>,
    ) -> Result<Vec<verify_again::Recipient>, OutreachError> {
        self.repo
            .fetch_unverified_since(campaign, since, until)
            .await
    }

    /// The email change and password reset links made at or after `since` and not used.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn count_unused_links_since(
        &self,
        since: DateTime<Utc>,
    ) -> Result<UnusedLinks, OutreachError> {
        self.repo.count_unused_links_since(since).await
    }

    /// Claims `user_id` for `campaign`, for an email that can only be written once the claim
    /// holds. `true` when this call claimed it; [`Self::send_claimed`] or [`Self::release`] comes
    /// next.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn claim(&self, campaign: &Campaign, user_id: Uuid) -> Result<bool, OutreachError> {
        self.repo.claim_send(campaign, user_id).await
    }

    /// Marks a claim whose email was never sent as failed, so a rerun tries the account again.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn release(&self, campaign: &Campaign, user_id: Uuid) -> Result<(), OutreachError> {
        self.repo
            .finish_send(campaign, user_id, SendStatus::Failed)
            .await
    }

    /// Sends `email` to `user_id`, claimed for `campaign` by [`Self::claim`], and marks the row as
    /// [`Self::send_once`] does.
    ///
    /// # Errors
    ///
    /// A database failure marking the row, which then stays pending.
    pub async fn send_claimed(
        &self,
        sender: &dyn EmailSender,
        campaign: &Campaign,
        user_id: Uuid,
        email: SendEmail,
    ) -> Result<SendOutcome, OutreachError> {
        match sender.send_email(email).await {
            Ok(()) => {
                self.repo
                    .finish_send(campaign, user_id, SendStatus::Sent)
                    .await?;
                Ok(SendOutcome::Sent)
            }
            Err(e @ (SendEmailError::ApiError(..) | SendEmailError::Unreachable(_))) => {
                self.repo
                    .finish_send(campaign, user_id, SendStatus::Failed)
                    .await?;
                Ok(SendOutcome::Failed(e))
            }
            Err(e @ SendEmailError::Network(_)) => Ok(SendOutcome::Unknown(e)),
        }
    }
}
