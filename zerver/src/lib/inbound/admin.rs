//! Account changes made from the server only, for `zerver-admin`. Nothing in the app reaches them.
//!
//! Each command takes the account `AuthService::fetch_account` found, goes through the services
//! the app's requests use, and writes an `admin_action_log` row naming the account by id, which
//! outlives the account. A change the account's own history should show also writes its
//! `user_audit_log` row. A failed log row is logged and never undoes the change.

use uuid::Uuid;
use zwipe_core::domain::Email;
use zwipe_core::domain::user::User;
use zwipe_core::domain::user::username::Username;

use crate::domain::access;
use crate::domain::access::models::{Feature, Grant, GrantOutcome, NewGrant};
use crate::domain::access::ports::{AccessError, AccessRepository};
use crate::domain::auth::models::account_ref::{AccountRef, FetchAccountError};
use crate::domain::auth::ports::AuthService;
use crate::domain::auth::requests::admin_change_email::AdminChangeEmailError;
use crate::domain::auth::requests::change_username::ChangeUsernameError;
use crate::domain::auth::requests::delete_user::DeleteUserError;
use crate::domain::auth::requests::revoke_sessions::{RevokeSessions, RevokeSessionsError};
use crate::domain::email::models::SendEmail;
use crate::domain::email::ports::EmailSender;
use crate::domain::metrics::models::kinds::{AdminAction, AuditAction};
use crate::domain::metrics::ports::MetricsService;
use crate::domain::outreach::models::campaign::{Campaign, Recipient};
use crate::domain::outreach::models::verify_again;
use crate::domain::outreach::ports::{OutreachError, OutreachRepository};
use crate::domain::outreach::services::{self as outreach, SendOutcome};
use crate::domain::user::models::account_summary::AccountSummary;
use crate::domain::user::models::get_user::GetUserError;
use crate::domain::user::ports::UserService;

/// Whether a rename tells the account, by email, that its old name is now reserved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenameNotice {
    /// Sends the notice, with replies going to `reply_to`.
    Send {
        /// Where a reply goes: the server's support address unless the command names another.
        reply_to: Email,
    },
    /// Sends nothing.
    Skip,
}

/// What an email a command sends did.
#[derive(Debug)]
pub enum NoticeOutcome {
    /// The email went out.
    Sent,
    /// The command asked for none.
    Skipped,
    /// The email failed, or the link it carries wasn't stored; the change stands.
    Failed(anyhow::Error),
}

impl<E: Into<anyhow::Error>> From<Result<(), E>> for NoticeOutcome {
    fn from(sent: Result<(), E>) -> Self {
        match sent {
            Ok(()) => Self::Sent,
            Err(e) => Self::Failed(e.into()),
        }
    }
}

/// What [`rename_account`] did.
#[derive(Debug)]
pub struct Renamed {
    /// The account's name before.
    pub old_username: Username,
    /// The account as it is now.
    pub user: User,
    /// What happened to the notice.
    pub notice: NoticeOutcome,
}

/// What [`change_email`] did.
#[derive(Debug)]
pub struct EmailSwitched {
    /// The account's address before.
    pub old_email: Email,
    /// The account as it is now, its new address unverified.
    pub user: User,
    /// The verification email to the new address.
    pub verification: NoticeOutcome,
    /// The notice to the old address.
    pub notice: NoticeOutcome,
}

/// Records `action` in `user_id`'s own audit log, logging a failure.
async fn audit(metrics: &impl MetricsService, user_id: Uuid, action: AuditAction) {
    if let Err(e) = metrics.record_audit(user_id, action).await {
        tracing::warn!(error = ?e, %action, "admin: audit row failed");
    }
}

/// Records that `action` ran against `account_id` in the `admin_action_log`, logging a failure.
async fn log_action(metrics: &impl MetricsService, account_id: Uuid, action: AdminAction) {
    if let Err(e) = metrics.record_admin_action(account_id, action).await {
        tracing::warn!(error = ?e, %action, "admin: action log row failed");
    }
}

/// Renames `user` to `new_username` the way a user's own change does, minus the password and the
/// reserved-name check, records the `username_changed` audit row and the `rename` action, then
/// sends or skips the reserved-name notice.
///
/// # Errors
///
/// The [`ChangeUsernameError`] from the rename: the same name, a name another account holds in
/// any case, or a database failure. A failed notice comes back as [`NoticeOutcome::Failed`],
/// since the rename has gone through by then.
pub async fn rename_account(
    auth: &impl AuthService,
    metrics: &impl MetricsService,
    user: &User,
    new_username: &Username,
    notice: RenameNotice,
) -> Result<Renamed, ChangeUsernameError> {
    let renamed = auth.admin_change_username(user, new_username).await?;
    audit(metrics, renamed.id, AuditAction::UsernameChanged).await;
    log_action(metrics, renamed.id, AdminAction::Rename).await;
    let notice = match notice {
        RenameNotice::Skip => NoticeOutcome::Skipped,
        RenameNotice::Send { reply_to } => auth
            .send_reserved_name_notice(&renamed, &user.username, &reply_to)
            .await
            .into(),
    };
    Ok(Renamed {
        old_username: user.username.clone(),
        user: renamed,
        notice,
    })
}

/// `user` at a glance: whether it is locked, when it was made and last active, its deck count and
/// its latest audit events. Changes nothing, and records the `show` action.
///
/// # Errors
///
/// [`GetUserError::NotFound`] when the account is gone, and [`GetUserError::Database`] on a
/// database failure.
pub async fn show_account(
    users: &impl UserService,
    metrics: &impl MetricsService,
    user: &User,
) -> Result<AccountSummary, GetUserError> {
    let summary = users.fetch_account_summary(user.id).await?;
    log_action(metrics, user.id, AdminAction::Show).await;
    Ok(summary)
}

/// Locks `user`: sign-in answers it as the wrong-password lockout does and its sessions stop
/// refreshing, until [`unlock_account`]. Records the `account_locked` audit row and the `lock`
/// action.
///
/// # Errors
///
/// A database failure.
pub async fn lock_account(
    auth: &impl AuthService,
    metrics: &impl MetricsService,
    user: &User,
    reason: Option<&str>,
) -> anyhow::Result<()> {
    auth.lock_account(user.id, reason).await?;
    audit(metrics, user.id, AuditAction::AccountLocked).await;
    log_action(metrics, user.id, AdminAction::Lock).await;
    Ok(())
}

/// Clears `user`'s lock, recording the `account_unlocked` audit row and the `unlock` action. A
/// running zerver's lockout for wrong passwords is its own and expires on its own.
///
/// # Errors
///
/// A database failure.
pub async fn unlock_account(
    auth: &impl AuthService,
    metrics: &impl MetricsService,
    user: &User,
) -> anyhow::Result<()> {
    auth.unlock_account(user.id).await?;
    audit(metrics, user.id, AuditAction::AccountUnlocked).await;
    log_action(metrics, user.id, AdminAction::Unlock).await;
    Ok(())
}

/// Revokes every refresh token `user` holds, so each device must sign in again once its access
/// token expires, and records the `signed_out_everywhere` audit row and the `sign_out_all`
/// action.
///
/// # Errors
///
/// The [`RevokeSessionsError`] on a database failure.
pub async fn sign_out_all(
    auth: &impl AuthService,
    metrics: &impl MetricsService,
    user: &User,
) -> Result<(), RevokeSessionsError> {
    auth.revoke_sessions(&RevokeSessions::new(user.id)).await?;
    audit(metrics, user.id, AuditAction::SignedOutEverywhere).await;
    log_action(metrics, user.id, AdminAction::SignOutAll).await;
    Ok(())
}

/// Why [`resend_verification`] sent nothing.
#[derive(Debug, thiserror::Error)]
pub enum ResendVerificationError {
    /// The account's email is verified already, as the app refuses too.
    #[error("the email is already verified")]
    AlreadyVerified,
    /// Storing the token or sending the email failed.
    #[error(transparent)]
    Send(#[from] anyhow::Error),
}

/// Sends `user` a fresh verification email the way the app's resend does, replacing any earlier
/// link, and records the `verification_email_sent` audit row and the `resend_verification`
/// action.
///
/// # Errors
///
/// [`ResendVerificationError::AlreadyVerified`] when the email is verified, and
/// [`ResendVerificationError::Send`] when the token or the email fails.
pub async fn resend_verification(
    auth: &impl AuthService,
    metrics: &impl MetricsService,
    user: &User,
) -> Result<(), ResendVerificationError> {
    if user.email_verified_at.is_some() {
        return Err(ResendVerificationError::AlreadyVerified);
    }
    auth.send_verification_email(user.id, user.email.as_ref())
        .await?;
    audit(metrics, user.id, AuditAction::VerificationEmailSent).await;
    log_action(metrics, user.id, AdminAction::ResendVerification).await;
    Ok(())
}

/// Deletes `user` and everything it owns, the way the user's own delete does but without the
/// password. Its audit rows go with it; the `delete` action stays in the `admin_action_log`.
///
/// # Errors
///
/// [`DeleteUserError::NotFound`] when the account is gone, and [`DeleteUserError::Database`] on a
/// database failure.
pub async fn delete_account(
    auth: &impl AuthService,
    metrics: &impl MetricsService,
    user: &User,
) -> Result<(), DeleteUserError> {
    auth.admin_delete_user(user.id).await?;
    tracing::info!(event = "admin_account_deleted", user_id = %user.id);
    log_action(metrics, user.id, AdminAction::Delete).await;
    Ok(())
}

/// Switches `user` to `new_email` at once: the same taken check as the user's own change, the new
/// address unverified and sent a verification email the way registration does, and the old
/// address told, with replies going to `reply_to`. Records the `email_changed` audit row and the
/// `change_email` action.
///
/// # Errors
///
/// [`AdminChangeEmailError::Unchanged`] when it already has the address,
/// [`AdminChangeEmailError::Taken`] when another account has it, or a database failure. A failed
/// email comes back in [`EmailSwitched`], since the switch has gone through by then.
pub async fn change_email(
    auth: &impl AuthService,
    metrics: &impl MetricsService,
    user: &User,
    new_email: &Email,
    reply_to: &Email,
) -> Result<EmailSwitched, AdminChangeEmailError> {
    let switched = auth.admin_change_email(user, new_email).await?;
    audit(metrics, switched.id, AuditAction::EmailChanged).await;
    log_action(metrics, switched.id, AdminAction::ChangeEmail).await;
    let verification = auth
        .send_verification_email(switched.id, switched.email.as_ref())
        .await
        .into();
    let notice = auth
        .send_email_changed_notice(&switched, &user.email, reply_to)
        .await
        .into();
    Ok(EmailSwitched {
        old_email: user.email.clone(),
        user: switched,
        verification,
        notice,
    })
}

/// Gives the account `grant` names its feature, recording the `access_grant` action. An account
/// that already holds a live grant of the feature is answered that grant, and nothing is changed
/// or recorded.
///
/// # Errors
///
/// A database failure.
pub async fn grant_access<R: AccessRepository>(
    access: &access::services::Service<R>,
    metrics: &impl MetricsService,
    grant: &NewGrant,
) -> Result<GrantOutcome, AccessError> {
    let outcome = access.grant(grant).await?;
    if matches!(outcome, GrantOutcome::Granted(_)) {
        log_action(metrics, grant.user_id, AdminAction::AccessGrant).await;
    }
    Ok(outcome)
}

/// Takes `feature` back from `user`, recording the `access_revoke` action. `None`, with nothing
/// changed or recorded, when the account has no grant of it to take.
///
/// # Errors
///
/// A database failure.
pub async fn revoke_access<R: AccessRepository>(
    access: &access::services::Service<R>,
    metrics: &impl MetricsService,
    user: &User,
    feature: Feature,
) -> Result<Option<Grant>, AccessError> {
    let revoked = access.revoke(user.id, feature).await?;
    if revoked.is_some() {
        log_action(metrics, user.id, AdminAction::AccessRevoke).await;
    }
    Ok(revoked)
}

/// Sends `recipient` the feedback `email` for `campaign` at most once, the way
/// [`outreach::Service::send_once`] does, and records the `feedback_ask` action for every send it
/// attempted, whatever the provider answered.
///
/// # Errors
///
/// A database failure claiming or marking the campaign row.
pub async fn send_feedback_ask<R: OutreachRepository>(
    outreach: &outreach::Service<R>,
    metrics: &impl MetricsService,
    sender: &dyn EmailSender,
    campaign: &Campaign,
    recipient: &Recipient,
    email: SendEmail,
) -> Result<SendOutcome, OutreachError> {
    let outcome = outreach
        .send_once(sender, campaign, recipient, email)
        .await?;
    if !matches!(outcome, SendOutcome::AlreadyClaimed) {
        log_action(metrics, recipient.user_id, AdminAction::FeedbackAsk).await;
    }
    Ok(outcome)
}

/// What [`verify_again()`] did for one account.
#[derive(Debug)]
pub enum VerifyAgainOutcome {
    /// The account was claimed or already held, as the [`SendOutcome`] says.
    Send(SendOutcome),
    /// The account no longer needs the email or can't have it, so nothing was claimed or sent.
    Skipped(VerifyAgainSkip),
}

/// Why [`verify_again()`] passed an account over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerifyAgainSkip {
    /// Its email is verified.
    Verified,
    /// An admin locked it.
    Locked,
    /// It was deleted.
    Gone,
}

/// Sends `user_id` a new verification link good for [`verify_again::LINK_LIFETIME`], at most once
/// for `campaign`, with replies going to `reply_to`.
///
/// The account is read again first, so one verified, locked or deleted since it was listed is
/// skipped, and the email goes to the address it has at that moment. The row is claimed before
/// the link is made: a link replaces the account's last one, and an account already sent the
/// campaign must keep the link it holds. A send the provider took writes the
/// `verification_email_sent` audit row and the `resend_verification` action, as
/// [`resend_verification`] does.
///
/// # Errors
///
/// A database failure. One while making the link marks the row failed, so a rerun tries the
/// account again.
pub async fn verify_again<R: OutreachRepository>(
    auth: &impl AuthService,
    outreach: &outreach::Service<R>,
    metrics: &impl MetricsService,
    sender: &dyn EmailSender,
    campaign: &Campaign,
    user_id: Uuid,
    reply_to: &Email,
) -> anyhow::Result<VerifyAgainOutcome> {
    let user = match auth.fetch_account(&AccountRef::Id(user_id)).await {
        Ok(user) => user,
        Err(FetchAccountError::NotFound(_)) => {
            return Ok(VerifyAgainOutcome::Skipped(VerifyAgainSkip::Gone));
        }
        Err(e @ FetchAccountError::Database(_)) => return Err(e.into()),
    };
    if user.email_verified_at.is_some() {
        return Ok(VerifyAgainOutcome::Skipped(VerifyAgainSkip::Verified));
    }
    if auth.fetch_account_lock(user_id).await?.is_some() {
        return Ok(VerifyAgainOutcome::Skipped(VerifyAgainSkip::Locked));
    }
    if !outreach.claim(campaign, user_id).await? {
        return Ok(VerifyAgainOutcome::Send(SendOutcome::AlreadyClaimed));
    }
    let link = match auth
        .issue_verification_link(user_id, verify_again::LINK_LIFETIME)
        .await
    {
        Ok(link) => link,
        Err(e) => {
            outreach.release(campaign, user_id).await?;
            return Err(e);
        }
    };
    let email = verify_again::compose(&user.username, &user.email, &link, reply_to);
    let outcome = outreach
        .send_claimed(sender, campaign, user_id, email)
        .await?;
    if matches!(outcome, SendOutcome::Sent) {
        audit(metrics, user_id, AuditAction::VerificationEmailSent).await;
        log_action(metrics, user_id, AdminAction::ResendVerification).await;
    }
    Ok(VerifyAgainOutcome::Send(outcome))
}
