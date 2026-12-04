use std::net::{IpAddr, Ipv6Addr};
use std::sync::{Arc, LazyLock};

use anyhow::anyhow;
use chrono::{DateTime, Duration, Utc};
use rand::Rng;
use sha2::Digest;
use tokio_util::task::TaskTracker;
use uuid::Uuid;
use zwipe_core::domain::Email;
use zwipe_core::domain::auth::models::access_token::AccessToken;
use zwipe_core::domain::auth::models::secret::Secret;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::user::User;
use zwipe_core::domain::user::models::reserved_username;
use zwipe_core::domain::user::username::Username;

use crate::domain::auth::lockout::LoginLockout;
use crate::domain::auth::models::UserWithPasswordHash;
use crate::domain::auth::models::access_token::{AccessTokenExt, JwtSecret};
use crate::domain::auth::models::account_lock::AccountLock;
use crate::domain::auth::models::account_ref::{AccountRef, FetchAccountError};
use crate::domain::auth::models::password::{self, HashedPassword, Password};
use crate::domain::auth::notice_cooldown::NoticeCooldown;
use crate::domain::auth::ports::{AuthRepository, AuthService};
use crate::domain::auth::requests::admin_change_email::AdminChangeEmailError;
use crate::domain::auth::requests::authenticate_user::{AuthenticateUser, AuthenticateUserError};
use crate::domain::auth::requests::cancel_email_change::CancelEmailChangeError;
use crate::domain::auth::requests::change_email::{ChangeEmail, ChangeEmailError};
use crate::domain::auth::requests::change_password::{ChangePassword, ChangePasswordError};
use crate::domain::auth::requests::change_username::{ChangeUsername, ChangeUsernameError};
use crate::domain::auth::requests::check_reset_token::CheckResetTokenError;
use crate::domain::auth::requests::confirm_email_change::{
    ConfirmEmailChange, ConfirmEmailChangeError, ConfirmedEmailChange,
};
use crate::domain::auth::requests::create_session::{
    CreateSession, CreateSessionError, IssuedRefreshToken,
};
use crate::domain::auth::requests::delete_user::{DeleteUser, DeleteUserError};
use crate::domain::auth::requests::refresh_session::{
    RefreshSession, RefreshSessionError, RotatedRefreshToken,
};
use crate::domain::auth::requests::register_user::{
    RegisterOutcome, RegisterUser, RegisterUserError,
};
use crate::domain::auth::requests::request_password_reset::{
    RequestPasswordReset, RequestPasswordResetError,
};
use crate::domain::auth::requests::resend_email_change::ResendEmailChangeError;
use crate::domain::auth::requests::reset_password::{ResetPassword, ResetPasswordError};
use crate::domain::auth::requests::revoke_sessions::{
    RevokeScope, RevokeSessions, RevokeSessionsError,
};
use crate::domain::auth::requests::verify_email::{VerifyEmail, VerifyEmailError};
use crate::domain::email::layout::{self, Gap};
use crate::domain::email::models::{SendEmail, SendEmailError};
use crate::domain::email::ports::EmailSender;
use crate::domain::user::ports::UserRepository;

/// Random bytes in a verify, reset or email change token, before hex encoding.
const TOKEN_BYTES: usize = 32;

/// How long an email verification link stays valid.
const VERIFY_EMAIL_LINK_LIFETIME: Duration = Duration::hours(24);

/// How long an email change confirmation link stays valid.
const EMAIL_CHANGE_LINK_LIFETIME: Duration = Duration::hours(24);

/// How long a password reset link stays valid.
const PASSWORD_RESET_LINK_LIFETIME: Duration = Duration::minutes(15);

/// When a link issued now with `lifetime` expires.
fn expiry_from_now(lifetime: Duration) -> anyhow::Result<DateTime<Utc>> {
    Utc::now()
        .checked_add_signed(lifetime)
        .ok_or_else(|| anyhow!("link expiry is past the last date chrono represents"))
}

/// A throwaway Argon2 hash used to equalize login timing for non-existent
/// accounts. Generated lazily with the same default Argon2 params as real
/// hashes, so verifying against it costs the same as verifying a real one. It
/// never matches any input; its only job is to burn equivalent CPU so a
/// missing account isn't measurably faster to reject than a real one with a
/// wrong password (which would leak whether the account exists: enumeration).
#[expect(
    clippy::expect_used,
    reason = "a fixed literal that meets the password policy; a unit test forces it"
)]
static TIMING_EQUALIZER_HASH: LazyLock<HashedPassword> = LazyLock::new(|| {
    Password::new("Zw1pe!Dummy#Hash7")
        .expect("timing-equalizer dummy password must satisfy the password policy")
        .hash()
        .expect("timing-equalizer dummy password must hash")
});

/// Authentication service implementation handling user registration, login, and session management.
///
/// This service orchestrates authentication operations by coordinating between:
/// - **[`AuthRepository`]**: Password hashing, refresh token rotation, credential updates
/// - **[`UserRepository`]**: User data retrieval
/// - **[`EmailSender`]**: Transactional email delivery (verification, password reset)
/// - **JWT Secret**: Access token generation
///
/// # Authorization Pattern
/// Operations that modify user data (change username/email/password, delete user)
/// require password re-authentication for security, even with a valid session.
#[derive(Debug, Clone)]
pub struct Service<AR, UR> {
    auth_repo: AR,
    user_repo: UR,
    email_sender: Arc<dyn EmailSender>,
    jwt_secret: JwtSecret,
    /// How long each minted access token stays valid.
    access_token_lifetime: Duration,
    /// Failed-login counters by account and address; shared by every clone.
    lockout: Arc<LoginLockout>,
    /// When each address last got an "account exists" notice; shared by every clone.
    account_exists_notices: Arc<NoticeCooldown>,
    /// Public web base URL for building verify/reset links (e.g. `https://zwipe.net`).
    web_base_url: String,
    /// User-facing support email address shown in transactional emails.
    support_email: String,
    /// The emails sent off the request path; shared by every clone.
    background_sends: TaskTracker,
}

/// The subject of the notice an account gets when Scotty claims its reserved name.
const RESERVED_NAME_SUBJECT: &str = "Your Zwipe username has changed";

/// Whether a rename checks the reserved list: a user's own change does, Scotty's admin rename
/// doesn't.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReservedCheck {
    /// A reserved name answers as a taken one.
    Apply,
    /// Any open name goes.
    Skip,
}

impl<AR, UR> Service<AR, UR>
where
    AR: AuthRepository,
    UR: UserRepository,
{
    /// Creates a new authentication service with the provided repositories,
    /// email sender, JWT secret and access token lifetime, public web base URL,
    /// and support email.
    pub fn new(
        auth_repo: AR,
        user_repo: UR,
        email_sender: Arc<dyn EmailSender>,
        jwt_secret: JwtSecret,
        access_token_lifetime: Duration,
        web_base_url: String,
        support_email: String,
    ) -> Self {
        Self {
            auth_repo,
            user_repo,
            email_sender,
            jwt_secret,
            access_token_lifetime,
            lockout: Arc::new(LoginLockout::default()),
            account_exists_notices: Arc::new(NoticeCooldown::default()),
            web_base_url,
            support_email,
            background_sends: TaskTracker::new(),
        }
    }

    /// The emails this service sends off the request path. A reply never waits on them; a caller
    /// that wants every started send finished can close the tracker and wait on it.
    pub fn background_sends(&self) -> &TaskTracker {
        &self.background_sends
    }

    /// Renames the account in `request` from `old_username`, answering a taken name, or a reserved
    /// one under [`ReservedCheck::Apply`], with [`ChangeUsernameError::Duplicate`]. A name another
    /// account holds in any case is taken; an account may rewrite how its own reserved name is
    /// written.
    async fn rename(
        &self,
        old_username: &Username,
        request: &ChangeUsername,
        reserved: ReservedCheck,
    ) -> Result<User, ChangeUsernameError> {
        if *old_username == request.new_username {
            return Err(ChangeUsernameError::Unchanged);
        }
        let reserved = reserved == ReservedCheck::Apply
            && reserved_username::is_reserved(&request.new_username)
            && !reserved_username::same_name(old_username, &request.new_username);
        if reserved
            || self
                .auth_repo
                .username_taken(&request.new_username, Some(request.user_id))
                .await
                .map_err(ChangeUsernameError::Database)?
        {
            return Err(ChangeUsernameError::Duplicate);
        }
        self.auth_repo.change_username(request).await
    }

    /// Sends a security notification email after a profile change.
    ///
    /// Fire-and-forget: the change has already been committed, so a delivery
    /// failure is logged but never surfaced to the caller.
    async fn send_change_notification(
        &self,
        user_id: Uuid,
        to_email: &str,
        subject: &str,
        html_body: String,
    ) {
        if let Err(e) = self
            .email_sender
            .send_email(SendEmail {
                to: to_email.to_string(),
                subject: subject.to_string(),
                html_body,
                text_body: None,
                reply_to: None,
                from_name: None,
                headers: Vec::new(),
            })
            .await
        {
            tracing::error!(event = "email_send_failure", user_id = %user_id, error = %e);
        }
    }

    /// Mails the link that confirms a pending email change.
    ///
    /// Runs in the background after the response, so a delivery failure is
    /// logged and never reaches the caller.
    async fn send_email_change_link(&self, user_id: Uuid, to_email: &str, raw_token: &str) {
        let link = format!("{}/confirm-email/{raw_token}", self.web_base_url);
        // Debug builds only, like `dev_email_verification`.
        #[cfg(debug_assertions)]
        tracing::warn!(
            event = "dev_email_change_confirmation",
            %user_id,
            confirm_link = %link,
            raw_token = %raw_token,
            "DEV ONLY: email change link (or POST the raw_token to /api/auth/confirm-email-change)"
        );
        let html =
            include_str!("email_templates/confirm_email_change.html").replace("{link}", &link);
        self.send_change_notification(user_id, to_email, "Confirm your new Zwipe email", html)
            .await;
    }

    /// Tells an address's owner that someone tried to register with it.
    ///
    /// Runs in the background after the response, so a delivery failure is
    /// logged and never reaches the caller.
    async fn send_account_exists_notice(&self, to_email: &str) {
        let html = include_str!("email_templates/account_exists.html")
            .replace("{support_email}", &escape_html(&self.support_email));
        if let Err(e) = self
            .email_sender
            .send_email(SendEmail {
                to: to_email.to_string(),
                subject: "You already have a Zwipe account".to_string(),
                html_body: html,
                text_body: None,
                reply_to: None,
                from_name: None,
                headers: Vec::new(),
            })
            .await
        {
            tracing::error!(event = "email_send_failure", kind = "account_exists", error = %e);
        }
    }

    /// Re-verifies a user's password for a sensitive operation (change
    /// email/username/password, delete account) **without** touching the login
    /// lockout and **without** minting a session.
    ///
    /// Account lockout is a *login* control. Coupling it to these endpoints
    /// (which are already tightly rate-limited per user) would let a stolen
    /// access token lock the owner out of login, and let a user lock themselves
    /// out by mistyping their current password. Brute-force protection here is
    /// the per-route rate limit, not the lockout. Unlike `authenticate_user`,
    /// this neither counts a failure toward the lockout nor issues tokens.
    async fn verify_password(
        &self,
        request: &AuthenticateUser,
    ) -> Result<User, AuthenticateUserError> {
        if !password::is_verifiable(request.password.read()) {
            return Err(AuthenticateUserError::PasswordTooLong);
        }
        let (user, password_hash) = self
            .auth_repo
            .fetch_user_with_password_hash(request)
            .await?
            .into_parts();

        let verified = password_hash
            .verify_blocking(&request.password)
            .await
            .map_err(AuthenticateUserError::FailedToVerify)?;

        if !verified {
            return Err(AuthenticateUserError::InvalidPassword);
        }

        Ok(user)
    }
}

/// The verification email around `link`.
fn verification_html(link: &str) -> String {
    layout::page(
        "Verify your Zwipe email",
        &[
            layout::paragraph("Hi,", Gap::Line),
            layout::paragraph(
                &format!(
                    "Click the link below to verify your email address. This link expires in {}.",
                    layout::emphasis("24 hours")
                ),
                Gap::Section,
            ),
            layout::link_line(link),
            layout::footer(
                "If you didn't create a Zwipe account, you can safely ignore this email.",
            ),
        ],
    )
}

/// The password reset email around `link`.
fn reset_html(link: &str) -> String {
    layout::page(
        "Reset your Zwipe password",
        &[
            layout::paragraph("Hi,", Gap::Line),
            layout::paragraph(
                &format!(
                    "We received a request to reset your password. Click the link below to choose a new one. This link expires in {}.",
                    layout::emphasis("15 minutes")
                ),
                Gap::Section,
            ),
            layout::link_line(link),
            layout::footer(
                "If you didn't request this, you can safely ignore this email. Your password has not been changed.",
            ),
        ],
    )
}

/// Minimal HTML escape for user-controlled values injected into email templates.
///
/// Usernames have no character whitelist (only length/whitespace/profanity rules),
/// so `<`, `>`, and `&` are all possible.
fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Generates a (raw, hash) hex-token pair.
///
/// 32 random bytes → hex-encode → raw token sent to client.
/// SHA-256 hash of raw → stored in database.
fn generate_hex_token() -> (String, String) {
    let mut bytes = [0u8; TOKEN_BYTES];
    rand::rng().fill_bytes(&mut bytes);
    let raw = hex::encode(bytes);
    let hash = hex::encode(sha2::Sha256::digest(raw.as_bytes()));
    (raw, hash)
}

impl<AR, UR> AuthService for Service<AR, UR>
where
    AR: AuthRepository + Clone,
    UR: UserRepository + Clone,
{
    // == config ==
    fn jwt_secret(&self) -> &JwtSecret {
        &self.jwt_secret
    }

    // == create ==
    async fn register_user(
        &self,
        request: &RegisterUser,
    ) -> Result<RegisterOutcome, RegisterUserError> {
        // Checked first so a taken email can only ever be what the insert
        // trips over. Usernames are public, so answering this inline tells
        // nobody anything new. A reserved name answers as a taken one, so the
        // list stays unread and older apps already understand it.
        if reserved_username::is_reserved(&request.username)
            || self
                .auth_repo
                .username_taken(&request.username, None)
                .await
                .map_err(RegisterUserError::Database)?
        {
            return Err(RegisterUserError::UsernameTaken);
        }

        // Both arms answer without waiting on Resend, so the response time
        // doesn't say which one ran.
        match self.auth_repo.create_user(request).await {
            Ok(user) => {
                let this = self.clone();
                let user_id = user.id;
                let to = user.email.to_string();
                self.background_sends.spawn(async move {
                    if let Err(e) = this.send_verification_email(user_id, &to).await {
                        tracing::error!(event = "verification_email_failed", %user_id, error = %e);
                    }
                });
                Ok(RegisterOutcome::Created(user))
            }
            Err(RegisterUserError::DuplicateEmail) => {
                tracing::info!(event = "register_existing_email");
                if self.account_exists_notices.try_send(request.email.as_ref()) {
                    let this = self.clone();
                    let to = request.email.to_string();
                    self.background_sends
                        .spawn(async move { this.send_account_exists_notice(&to).await });
                }
                Ok(RegisterOutcome::EmailTaken)
            }
            Err(e) => Err(e),
        }
    }

    async fn authenticate_user(
        &self,
        request: &AuthenticateUser,
    ) -> Result<Session, AuthenticateUserError> {
        // Before the lookup, so the answer is the same for every account and
        // no oversized password reaches Argon2 or the lockout.
        if !password::is_verifiable(request.password.read()) {
            return Err(AuthenticateUserError::PasswordTooLong);
        }
        let user_with_password_hash: UserWithPasswordHash = match self
            .auth_repo
            .fetch_user_with_password_hash(request)
            .await
        {
            Ok(user) => user,
            Err(AuthenticateUserError::UserNotFound) => {
                // Equalize timing with the wrong-password path: run an Argon2
                // verify against a dummy hash so a non-existent account isn't
                // measurably faster to reject (prevents username/email
                // enumeration via response timing). Result is discarded; it
                // never matches.
                let _ = TIMING_EQUALIZER_HASH
                    .verify_blocking(&request.password)
                    .await;
                tracing::warn!(event = "login_failure", reason = "user_not_found", identifier = %request.identifier);
                return Err(AuthenticateUserError::UserNotFound);
            }
            Err(e) => return Err(e),
        };

        // The lockout is keyed by account and address, so only the address
        // that got the password wrong is held off; it is checked before
        // Argon2 to spare the hashing. A request with no address (there is
        // always one over HTTP) shares the unspecified key.
        let client_ip = request
            .client_ip
            .unwrap_or(IpAddr::V6(Ipv6Addr::UNSPECIFIED));
        if self
            .lockout
            .is_locked(user_with_password_hash.id, client_ip)
        {
            tracing::warn!(event = "login_failure", reason = "locked", identifier = %request.identifier, ip = %client_ip);
            return Err(AuthenticateUserError::AccountLocked);
        }
        // An admin's lock holds every address off, answered as the lockout is.
        if self
            .auth_repo
            .fetch_account_lock(user_with_password_hash.id)
            .await
            .map_err(AuthenticateUserError::Database)?
            .is_some()
        {
            tracing::warn!(event = "login_failure", reason = "admin_locked", identifier = %request.identifier);
            return Err(AuthenticateUserError::AccountLocked);
        }

        let (user, password_hash) = user_with_password_hash.into_parts();

        let verified = password_hash
            .verify_blocking(&request.password)
            .await
            .map_err(AuthenticateUserError::FailedToVerify)?;

        if !verified {
            if self.lockout.record_failure(user.id, client_ip) {
                tracing::warn!(event = "login_lockout", identifier = %request.identifier, ip = %client_ip);
            }
            tracing::warn!(event = "login_failure", reason = "invalid_password", identifier = %request.identifier);
            return Err(AuthenticateUserError::InvalidPassword);
        }

        self.lockout.clear(user.id, client_ip);
        tracing::info!(event = "login_success", identifier = %request.identifier);

        let settings = self
            .user_repo
            .fetch_settings(user.id)
            .await
            .unwrap_or_default();

        let IssuedRefreshToken {
            refresh_token,
            family_id,
        } = self
            .auth_repo
            .create_refresh_token(user.id, request.platform, request.client_version.clone())
            .await?;

        let access_token = AccessToken::generate(
            &user,
            request.platform,
            Some(family_id),
            &self.jwt_secret,
            self.access_token_lifetime,
        )
        .map_err(|e| AuthenticateUserError::FailedAccessToken(anyhow!("{e}")))?;

        Ok(Session {
            user,
            access_token,
            refresh_token,
            settings,
        })
    }

    async fn create_session(&self, request: &CreateSession) -> Result<Session, CreateSessionError> {
        let user = self.user_repo.fetch_user(request.user_id).await?;
        let settings = self
            .user_repo
            .fetch_settings(request.user_id)
            .await
            .unwrap_or_default();

        let IssuedRefreshToken {
            refresh_token,
            family_id,
        } = self
            .auth_repo
            .create_refresh_token(
                request.user_id,
                request.platform,
                request.client_version.clone(),
            )
            .await?;

        let access_token = AccessToken::generate(
            &user,
            request.platform,
            Some(family_id),
            &self.jwt_secret,
            self.access_token_lifetime,
        )?;

        let session = Session {
            user,
            access_token,
            refresh_token,
            settings,
        };

        Ok(session)
    }

    async fn refresh_session(
        &self,
        request: &RefreshSession,
    ) -> Result<Session, RefreshSessionError> {
        let user = self.user_repo.fetch_user(request.user_id).await?;
        if self
            .auth_repo
            .fetch_account_lock(request.user_id)
            .await
            .map_err(RefreshSessionError::Database)?
            .is_some()
        {
            return Err(RefreshSessionError::AccountLocked(request.user_id));
        }
        let settings = self
            .user_repo
            .fetch_settings(request.user_id)
            .await
            .unwrap_or_default();

        let RotatedRefreshToken {
            refresh_token,
            family_id,
            platform,
        } = self.auth_repo.use_refresh_token(request).await?;

        let access_token = AccessToken::generate(
            &user,
            platform,
            Some(family_id),
            &self.jwt_secret,
            self.access_token_lifetime,
        )?;

        let session = Session {
            user,
            access_token,
            refresh_token,
            settings,
        };

        Ok(session)
    }

    async fn revoke_sessions(&self, request: &RevokeSessions) -> Result<(), RevokeSessionsError> {
        match request.scope {
            RevokeScope::Everywhere => {
                self.auth_repo
                    .delete_users_refresh_tokens(request.user_id)
                    .await
            }
            RevokeScope::Family(family_id) => {
                self.auth_repo
                    .delete_refresh_token_family(request.user_id, family_id)
                    .await
            }
        }
    }

    async fn fetch_refresh_family(
        &self,
        request: &RefreshSession,
    ) -> Result<Option<Uuid>, RevokeSessionsError> {
        self.auth_repo.fetch_refresh_family(request).await
    }

    // == update ==
    async fn change_username(&self, request: &ChangeUsername) -> Result<User, ChangeUsernameError> {
        let old_username = self.verify_password(&request.into()).await?.username;
        let user = self
            .rename(&old_username, request, ReservedCheck::Apply)
            .await?;

        let html = include_str!("email_templates/username_changed.html")
            .replace("{old_username}", &escape_html(&old_username))
            .replace("{new_username}", &escape_html(&user.username));
        self.send_change_notification(
            user.id,
            user.email.as_ref(),
            "Your Zwipe username was changed",
            html,
        )
        .await;

        Ok(user)
    }

    async fn fetch_account(&self, account: &AccountRef) -> Result<User, FetchAccountError> {
        let user_id = match account {
            AccountRef::Id(id) => Some(*id),
            AccountRef::Username(username) => {
                self.auth_repo.fetch_user_id_by_username(username).await?
            }
            AccountRef::Email(email) => {
                self.auth_repo
                    .fetch_user_id_by_email(email.as_ref())
                    .await?
            }
        };
        let missing = || FetchAccountError::NotFound(account.clone());
        let Some(user_id) = user_id else {
            return Err(missing());
        };
        let lookup = AuthenticateUser {
            identifier: user_id.to_string(),
            password: Secret::new(""),
            platform: None,
            client_version: None,
            client_ip: None,
        };
        match self.auth_repo.fetch_user_with_password_hash(&lookup).await {
            Ok(held) => Ok(held.into()),
            Err(AuthenticateUserError::UserNotFound) => Err(missing()),
            Err(e) => Err(FetchAccountError::Database(e.into())),
        }
    }

    async fn admin_delete_user(&self, user_id: Uuid) -> Result<(), DeleteUserError> {
        self.auth_repo
            .delete_user(&DeleteUser {
                user_id,
                password: Secret::new(""),
            })
            .await
    }

    async fn admin_change_username(
        &self,
        user: &User,
        new_username: &Username,
    ) -> Result<User, ChangeUsernameError> {
        let request = ChangeUsername {
            user_id: user.id,
            new_username: new_username.clone(),
            password: Secret::new(""),
        };
        self.rename(&user.username, &request, ReservedCheck::Skip)
            .await
    }

    async fn fetch_account_lock(
        &self,
        user_id: Uuid,
    ) -> Result<Option<AccountLock>, anyhow::Error> {
        self.auth_repo.fetch_account_lock(user_id).await
    }

    async fn lock_account(&self, user_id: Uuid, reason: Option<&str>) -> Result<(), anyhow::Error> {
        self.auth_repo.lock_account(user_id, reason).await?;
        tracing::info!(event = "account_locked", %user_id);
        Ok(())
    }

    async fn unlock_account(&self, user_id: Uuid) -> Result<(), anyhow::Error> {
        self.auth_repo.unlock_account(user_id).await?;
        tracing::info!(event = "account_unlocked", %user_id);
        Ok(())
    }

    async fn check_admin_email_change(
        &self,
        user: &User,
        email: &Email,
    ) -> Result<(), AdminChangeEmailError> {
        if user.email.as_ref() == email.as_ref() {
            return Err(AdminChangeEmailError::Unchanged);
        }
        let holder = self
            .auth_repo
            .fetch_user_id_by_email(email.as_ref())
            .await?;
        if holder.is_some_and(|id| id != user.id) {
            return Err(AdminChangeEmailError::Taken);
        }
        Ok(())
    }

    async fn admin_change_email(
        &self,
        user: &User,
        email: &Email,
    ) -> Result<User, AdminChangeEmailError> {
        self.check_admin_email_change(user, email).await?;
        let switched = self.auth_repo.admin_change_email(user.id, email).await?;
        tracing::info!(event = "admin_email_changed", user_id = %user.id);
        Ok(switched)
    }

    async fn send_email_changed_notice(
        &self,
        user: &User,
        old_email: &Email,
        reply_to: &Email,
    ) -> Result<(), SendEmailError> {
        let html = include_str!("email_templates/email_changed.html")
            .replace("{new_email}", &escape_html(user.email.as_ref()))
            .replace("{support_email}", &escape_html(&self.support_email));
        self.email_sender
            .send_email(SendEmail {
                to: old_email.to_string(),
                subject: "Your Zwipe email was changed".to_owned(),
                html_body: html,
                text_body: None,
                reply_to: Some(reply_to.to_string()),
                from_name: None,
                headers: Vec::new(),
            })
            .await
    }

    async fn send_reserved_name_notice(
        &self,
        user: &User,
        old_username: &Username,
        reply_to: &Email,
    ) -> Result<(), SendEmailError> {
        let fill = |template: &str, old: &str, new: &str| {
            template
                .replace("{old_username}", old)
                .replace("{new_username}", new)
        };
        let html = fill(
            include_str!("email_templates/reserved_username.html"),
            &escape_html(old_username),
            &escape_html(&user.username),
        );
        let text = fill(
            include_str!("email_templates/reserved_username.txt"),
            old_username,
            &user.username,
        );
        self.email_sender
            .send_email(SendEmail {
                to: user.email.to_string(),
                subject: RESERVED_NAME_SUBJECT.to_owned(),
                html_body: html,
                text_body: Some(text),
                reply_to: Some(reply_to.to_string()),
                from_name: None,
                headers: Vec::new(),
            })
            .await
    }

    async fn change_password_and_revoke_sessions(
        &self,
        request: &ChangePassword,
    ) -> Result<(), ChangePasswordError> {
        let user = self.verify_password(&request.into()).await?;
        self.auth_repo
            .change_password_and_revoke_sessions(request)
            .await?;

        let html = include_str!("email_templates/password_changed.html").to_string();
        self.send_change_notification(
            user.id,
            user.email.as_ref(),
            "Your Zwipe password was changed",
            html,
        )
        .await;

        Ok(())
    }

    // == delete ==
    async fn request_email_change(&self, request: &ChangeEmail) -> Result<User, ChangeEmailError> {
        let mut user = self.verify_password(&request.into()).await?;
        if user.email.as_ref() == request.email.as_ref() {
            return Err(ChangeEmailError::Unchanged);
        }

        let (raw, hash) = generate_hex_token();
        let expires_at =
            expiry_from_now(EMAIL_CHANGE_LINK_LIFETIME).map_err(ChangeEmailError::Database)?;
        self.auth_repo
            .store_email_change_request(user.id, &request.email, hash, expires_at)
            .await?;

        // Both arms store the request and answer the same; only the free one
        // mails, and it mails off the request path.
        let taken = self
            .auth_repo
            .fetch_user_id_by_email(request.email.as_ref())
            .await
            .map_err(ChangeEmailError::Database)?
            .is_some();
        if taken {
            tracing::info!(event = "email_change_taken", user_id = %user.id);
        } else {
            let this = self.clone();
            let user_id = user.id;
            let to = request.email.to_string();
            self.background_sends
                .spawn(async move { this.send_email_change_link(user_id, &to, &raw).await });
        }

        user.pending_email = Some(request.email.clone());
        user.pending_email_expires_at = Some(expires_at);
        Ok(user)
    }

    async fn cancel_email_change(&self, user_id: Uuid) -> Result<(), CancelEmailChangeError> {
        self.auth_repo.delete_email_change_request(user_id).await?;
        tracing::info!(event = "email_change_cancelled", user_id = %user_id);
        Ok(())
    }

    async fn resend_email_change(&self, user: &User) -> Result<(), ResendEmailChangeError> {
        let Some(pending) = user.pending_email.as_ref() else {
            return Err(ResendEmailChangeError::NoPendingChange);
        };

        let (raw, hash) = generate_hex_token();
        let expires_at = expiry_from_now(EMAIL_CHANGE_LINK_LIFETIME)
            .map_err(ResendEmailChangeError::Database)?;
        self.auth_repo
            .store_email_change_request(user.id, pending, hash, expires_at)
            .await
            .map_err(|e| ResendEmailChangeError::Database(e.into()))?;

        // As in `request_email_change`: only a free address is mailed, off
        // the request path, and the answer is the same either way.
        let taken = self
            .auth_repo
            .fetch_user_id_by_email(pending.as_ref())
            .await
            .map_err(ResendEmailChangeError::Database)?
            .is_some_and(|owner| owner != user.id);
        if taken {
            tracing::info!(event = "email_change_resend_taken", user_id = %user.id);
        } else {
            let this = self.clone();
            let user_id = user.id;
            let to = pending.to_string();
            self.background_sends
                .spawn(async move { this.send_email_change_link(user_id, &to, &raw).await });
        }
        Ok(())
    }

    async fn confirm_email_change(
        &self,
        request: &ConfirmEmailChange,
    ) -> Result<User, ConfirmEmailChangeError> {
        let hash = hex::encode(sha2::Sha256::digest(request.token.as_bytes()));
        let ConfirmedEmailChange { user, old_email } =
            self.auth_repo.use_email_change_request(&hash).await?;
        tracing::info!(event = "email_change_confirmed", user_id = %user.id);

        // Notify the OLD address: the new one is what an attacker would control.
        let html = include_str!("email_templates/email_changed.html")
            .replace("{new_email}", &escape_html(user.email.as_ref()))
            .replace("{support_email}", &escape_html(&self.support_email));
        self.send_change_notification(
            user.id,
            old_email.as_ref(),
            "Your Zwipe email was changed",
            html,
        )
        .await;

        Ok(user)
    }

    async fn delete_user(&self, request: &DeleteUser) -> Result<(), DeleteUserError> {
        self.verify_password(&request.into()).await?;
        self.auth_repo.delete_user(request).await
    }

    // == email verification ==

    async fn send_verification_email(
        &self,
        user_id: Uuid,
        to_email: &str,
    ) -> Result<(), anyhow::Error> {
        self.auth_repo
            .delete_email_verification_tokens(user_id)
            .await?;

        let (raw, hash) = generate_hex_token();
        let expires_at = expiry_from_now(VERIFY_EMAIL_LINK_LIFETIME)?;

        self.auth_repo
            .store_email_verification_token(user_id, hash, expires_at)
            .await
            .map_err(|e| anyhow!("{e}"))?;

        let link = format!("{}/verify/{raw}", self.web_base_url);
        // Dev convenience: surface the link + raw token in the server log so a
        // developer can verify an email without a working email provider. Debug
        // builds only; a release build never logs a live verification token.
        #[cfg(debug_assertions)]
        tracing::warn!(
            event = "dev_email_verification",
            %user_id,
            verify_link = %link,
            raw_token = %raw,
            "DEV ONLY: email verification link (or POST the raw_token to /api/auth/verify-email)"
        );
        let html = verification_html(&link);

        self.email_sender
            .send_email(SendEmail {
                to: to_email.to_string(),
                subject: "Verify your Zwipe email".to_string(),
                html_body: html,
                text_body: None,
                reply_to: None,
                from_name: None,
                headers: Vec::new(),
            })
            .await
            .map_err(|e| anyhow!("{e}"))?;

        Ok(())
    }

    async fn verify_email(&self, request: &VerifyEmail) -> Result<(), VerifyEmailError> {
        let hash = hex::encode(sha2::Sha256::digest(request.token.as_bytes()));
        let user_id = self.auth_repo.use_email_verification_token(&hash).await?;
        self.auth_repo.mark_email_verified(user_id).await?;
        tracing::info!(event = "email_verified", user_id = %user_id);
        Ok(())
    }

    // == password reset ==

    async fn request_password_reset(
        &self,
        request: &RequestPasswordReset,
    ) -> Result<(), RequestPasswordResetError> {
        // Silently return Ok; never reveal whether an email is registered
        let Some(user_id) = self
            .auth_repo
            .fetch_user_id_by_email(&request.email)
            .await?
        else {
            tracing::debug!(event = "password_reset_unknown_email");
            return Ok(());
        };

        if self
            .auth_repo
            .is_password_reset_on_cooldown(user_id)
            .await?
        {
            tracing::debug!(event = "password_reset_cooldown", user_id = %user_id);
            return Ok(());
        }

        self.auth_repo.delete_password_reset_tokens(user_id).await?;

        let (raw, hash) = generate_hex_token();
        let expires_at = expiry_from_now(PASSWORD_RESET_LINK_LIFETIME)?;

        self.auth_repo
            .store_password_reset_token(user_id, hash, expires_at)
            .await?;

        let link = format!("{}/reset/{raw}", self.web_base_url);
        // Dev convenience: same as verification, surface the reset link + token
        // so password reset is testable without an email provider. Debug only.
        #[cfg(debug_assertions)]
        tracing::warn!(
            event = "dev_password_reset",
            %user_id,
            reset_link = %link,
            raw_token = %raw,
            "DEV ONLY: password reset link (or POST the raw_token to /api/auth/reset-password)"
        );
        let html = reset_html(&link);

        if let Err(e) = self
            .email_sender
            .send_email(SendEmail {
                to: request.email.clone(),
                subject: "Reset your Zwipe password".to_string(),
                html_body: html,
                text_body: None,
                reply_to: None,
                from_name: None,
                headers: Vec::new(),
            })
            .await
        {
            tracing::error!(event = "email_send_failure", error = %e);
        }

        tracing::info!(event = "password_reset_requested", user_id = %user_id);
        Ok(())
    }

    async fn check_reset_token(&self, token: &str) -> Result<(), CheckResetTokenError> {
        let hash = hex::encode(sha2::Sha256::digest(token.as_bytes()));
        if self.auth_repo.password_reset_token_is_live(&hash).await? {
            Ok(())
        } else {
            Err(CheckResetTokenError::InvalidToken)
        }
    }

    async fn reset_password(
        &self,
        request: &ResetPassword,
    ) -> Result<uuid::Uuid, ResetPasswordError> {
        let hash = hex::encode(sha2::Sha256::digest(request.token.as_bytes()));
        let user_id = self.auth_repo.use_password_reset_token(&hash).await?;
        self.auth_repo
            .reset_password_and_revoke_sessions(user_id, request.new_password_hash.clone())
            .await?;
        tracing::info!(event = "password_reset_success", user_id = %user_id);
        Ok(user_id)
    }
}

#[cfg(test)]
mod tests {
    use super::TIMING_EQUALIZER_HASH;

    #[test]
    fn timing_equalizer_hash_is_valid_and_never_matches() {
        // Forces lazy init (so a policy-violating dummy fails here, not at first
        // login) and confirms it verifies like a real hash: Ok(false), not Err.
        assert!(matches!(
            TIMING_EQUALIZER_HASH.verify("definitely-not-the-dummy"),
            Ok(false)
        ));
    }
}
