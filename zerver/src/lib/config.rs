//! Application configuration loaded from environment variables.
//!
//! Uses [`dotenvy`] to load `.env` files, with all configuration values
//! required at startup. Missing or invalid values cause immediate failure
//! with descriptive error messages.

use anyhow::Context;
use axum::http::HeaderValue;
use chrono::Duration;
use zwipe_core::version::Version;

use crate::domain::auth::models::access_token::JwtSecret;
use crate::domain::outreach::models::unsubscribe::UnsubscribeSecret;

/// Environment variable key for the JWT signing secret.
const JWT_SECRET_KEY: &str = "JWT_SECRET";

/// Environment variable key for the PostgreSQL connection URL.
const DATABASE_URL_KEY: &str = "DATABASE_URL";

/// Environment variable key for the server bind address (e.g., "127.0.0.1:3000").
const BIND_ADDRESS_KEY: &str = "BIND_ADDRESS";

/// Environment variable key for the log level (e.g., "debug", "info", "warn").
const RUST_LOG_KEY: &str = "RUST_LOG";

/// Environment variable key for enabling backtraces ("1" or "full").
const RUST_BACKTRACE_KEY: &str = "RUST_BACKTRACE";

/// Environment variable key for allowed CORS origins (comma-separated).
const ALLOWED_ORIGINS_KEY: &str = "ALLOWED_ORIGINS";

/// Environment variable key for the Resend email API key.
const RESEND_API_KEY_KEY: &str = "RESEND_API_KEY";

/// Environment variable key for the outbound email sender address.
const RESEND_EMAIL_FROM_KEY: &str = "RESEND_EMAIL_FROM";

/// Environment variable key for the log file directory.
const LOG_DIR_KEY: &str = "LOG_DIR";
const HEALTHCHECK_PING_URL_KEY: &str = "HEALTHCHECK_PING_URL";
/// `on` lets zervice remove the printings Scryfall deleted; anything else, it only logs its plan.
const PRINTING_REMOVAL_KEY: &str = "PRINTING_REMOVAL";
/// `true` makes a zervice run preview its changes instead of writing them.
const ZERVICE_DRY_RUN_KEY: &str = "ZERVICE_DRY_RUN";

/// Default log directory on production servers.
const LOG_DIR_DEFAULT: &str = "/var/log/zwipe";

/// Environment variable key for the minimum supported client app version.
const MIN_CLIENT_VERSION_KEY: &str = "MIN_CLIENT_VERSION";

/// Default minimum client version. `0.0.0` means the gate is open.
const MIN_CLIENT_VERSION_DEFAULT: &str = "0.0.0";

/// Environment variable key for the access token lifetime in whole minutes.
const ACCESS_TOKEN_MINUTES_KEY: &str = "ACCESS_TOKEN_MINUTES";

/// Default access token lifetime: 24 hours.
const ACCESS_TOKEN_MINUTES_DEFAULT: i64 = 1440;

/// Longest access token lifetime accepted: the default. A token is meant to
/// get shorter from here, and a stray digit must not mint tokens that outlive
/// the refresh family.
const ACCESS_TOKEN_MINUTES_MAX: i64 = ACCESS_TOKEN_MINUTES_DEFAULT;

/// Environment variable key for the refresh reuse window in whole seconds.
const REFRESH_REUSE_SECONDS_KEY: &str = "REFRESH_REUSE_SECONDS";

/// Default refresh reuse window: 30 seconds, room for two tabs or two calls
/// racing on one refresh token.
const REFRESH_REUSE_SECONDS_DEFAULT: i64 = 30;

/// Longest refresh reuse window accepted. Past a few minutes it stops being a
/// race and starts being a replay a thief could hide in.
const REFRESH_REUSE_SECONDS_MAX: i64 = 300;

/// Environment variable key for the public web base URL (email verify/reset links).
const WEB_BASE_URL_KEY: &str = "WEB_BASE_URL";

/// Default public web base URL: the shared `site` constant (debug builds
/// resolve to the local zite dev server, so locally logged verification/reset
/// links open end-to-end); the env var overrides it either way.
const WEB_BASE_URL_DEFAULT: &str = zwipe_core::domain::site::WEB_BASE;

/// Environment variable key for the user-facing support email address.
const SUPPORT_EMAIL_ADDRESS_KEY: &str = "SUPPORT_EMAIL_ADDRESS";

/// Default user-facing support email address.
const SUPPORT_EMAIL_ADDRESS_DEFAULT: &str = zwipe_core::domain::site::SUPPORT_EMAIL;

/// Environment variable key for the secret that signs and checks outreach unsubscribe links.
const EMAIL_UNSUBSCRIBE_SECRET_KEY: &str = "EMAIL_UNSUBSCRIBE_SECRET";

/// Environment variable key for where replies to Scotty's feedback email go.
const FEEDBACK_REPLY_TO_KEY: &str = "FEEDBACK_REPLY_TO";

/// Environment variable key for the public API base URL, the host of the one-click unsubscribe
/// links zerver-admin puts in outreach email.
const API_BASE_URL_KEY: &str = "API_BASE_URL";

/// Default public API base URL: the shared `site` constant.
const API_BASE_URL_DEFAULT: &str = zwipe_core::domain::site::API_BASE;

/// Application configuration loaded from environment variables.
///
/// All fields are required and validated at construction time.
pub struct Config {
    /// Secret key for signing and verifying JWT tokens.
    pub jwt_secret: JwtSecret,

    /// PostgreSQL connection URL (e.g., `"postgres://user:pass@host/db"`).
    pub database_url: String,

    /// Address to bind the HTTP server to (e.g., "127.0.0.1:3000"). Keep it on
    /// loopback in production: the rate limiter trusts `CF-Connecting-IP` only
    /// because `cloudflared` is the one thing that can connect (see
    /// [`CfConnectingIpKeyExtractor`](crate::inbound::http::middleware::CfConnectingIpKeyExtractor)).
    pub bind_address: String,

    /// Tracing filter directive(s). Accepts a bare level (`"info"`) or
    /// per-target directives (`"info,sqlx=warn,zwipe=debug"`), fed to
    /// `tracing_subscriber::EnvFilter`.
    pub rust_log: String,

    /// Backtrace configuration for error reporting.
    pub rust_backtrace: String,

    /// CORS allowed origins for cross-origin requests.
    pub allowed_origins: Vec<HeaderValue>,

    /// Resend API key for sending transactional email.
    pub resend_api_key: String,

    /// Sender address for outbound email (e.g. `"noreply@zwipe.net"`).
    pub resend_from_email: String,

    /// Directory for rolling log files. Defaults to `/var/log/zwipe` if not set.
    pub log_dir: String,

    /// Minimum app version allowed to talk to this server (force-update gate).
    /// Defaults to `0.0.0` (gate open) if not set. Flipping the gate = edit
    /// `.env` on the server + restart zerver; no code deploy.
    pub min_client_version: String,

    /// How long a freshly minted access JWT stays valid. Defaults to 24 hours.
    /// Shortening it = edit `.env` on the server + restart zerver; no deploy.
    pub access_token_lifetime: Duration,

    /// How long after a refresh token is rotated a second presentation of it
    /// gets the same successor instead of revoking the family (two tabs
    /// racing). Defaults to 30 seconds; 0 turns it off. Edit `.env` +
    /// restart; no deploy.
    pub refresh_reuse_window: Duration,

    /// Public web base URL used to build email verify/reset links. Defaults to
    /// `https://zwipe.net`. A domain change = edit `.env` + restart; no deploy.
    pub web_base_url: String,

    /// User-facing support email shown in transactional emails. Defaults to
    /// `support@zwipe.net`.
    pub support_email_address: String,

    /// The secret that checks outreach unsubscribe links (`EMAIL_UNSUBSCRIBE_SECRET`). Optional:
    /// unset, every unsubscribe answers 500 and is logged, so set it before any outreach email
    /// goes out, to the same value zerver-admin signs with.
    pub unsubscribe_secret: Option<UnsubscribeSecret>,
}

/// Redacted: the database URL carries its password, and the JWT secret and
/// Resend key are secrets.
impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("jwt_secret", &self.jwt_secret)
            .field("database_url", &"REDACTED")
            .field("bind_address", &self.bind_address)
            .field("rust_log", &self.rust_log)
            .field("rust_backtrace", &self.rust_backtrace)
            .field("allowed_origins", &self.allowed_origins)
            .field("resend_api_key", &"REDACTED")
            .field("resend_from_email", &self.resend_from_email)
            .field("log_dir", &self.log_dir)
            .field("min_client_version", &self.min_client_version)
            .field("access_token_lifetime", &self.access_token_lifetime)
            .field("refresh_reuse_window", &self.refresh_reuse_window)
            .field("web_base_url", &self.web_base_url)
            .field("support_email_address", &self.support_email_address)
            .field("unsubscribe_secret", &self.unsubscribe_secret)
            .finish()
    }
}

impl Config {
    /// Loads configuration from environment variables.
    ///
    /// Attempts to load a `.env` file first, then reads required variables.
    ///
    /// # Errors
    ///
    /// Returns an error if any required variable is missing or invalid.
    pub fn from_env() -> anyhow::Result<Self> {
        dotenvy::dotenv().ok();
        let jwt_secret = JwtSecret::new(&env_var_by_key(JWT_SECRET_KEY)?)
            .context("invalid jwt secret from env")?;
        let database_url = env_var_by_key(DATABASE_URL_KEY)?;
        let bind_address = env_var_by_key(BIND_ADDRESS_KEY)?;
        let rust_log = env_var_by_key(RUST_LOG_KEY)?;
        let rust_backtrace = env_var_by_key(RUST_BACKTRACE_KEY)?;
        let allowed_origins: Vec<HeaderValue> = env_var_by_key(ALLOWED_ORIGINS_KEY)?
            .split(',')
            .map(str::parse)
            .collect::<Result<Vec<HeaderValue>, _>>()?;
        let resend_api_key = env_var_by_key(RESEND_API_KEY_KEY)?;
        let resend_from_email = env_var_by_key(RESEND_EMAIL_FROM_KEY)?;
        let log_dir = std::env::var(LOG_DIR_KEY).unwrap_or_else(|_| LOG_DIR_DEFAULT.to_string());
        let min_client_version = std::env::var(MIN_CLIENT_VERSION_KEY)
            .unwrap_or_else(|_| MIN_CLIENT_VERSION_DEFAULT.to_string());
        if min_client_version.parse::<Version>().is_err() {
            anyhow::bail!(
                "invalid {MIN_CLIENT_VERSION_KEY}: {min_client_version:?} (expected x.y.z)"
            );
        }
        let access_token_minutes = match std::env::var(ACCESS_TOKEN_MINUTES_KEY) {
            Ok(raw) => match raw.trim().parse::<i64>() {
                Ok(minutes) if (1..=ACCESS_TOKEN_MINUTES_MAX).contains(&minutes) => minutes,
                _ => anyhow::bail!(
                    "invalid {ACCESS_TOKEN_MINUTES_KEY}: {raw:?} (expected a whole number of minutes from 1 to {ACCESS_TOKEN_MINUTES_MAX})"
                ),
            },
            Err(_) => ACCESS_TOKEN_MINUTES_DEFAULT,
        };
        let access_token_lifetime = Duration::minutes(access_token_minutes);
        let refresh_reuse_seconds = match std::env::var(REFRESH_REUSE_SECONDS_KEY) {
            Ok(raw) => match raw.trim().parse::<i64>() {
                Ok(seconds) if (0..=REFRESH_REUSE_SECONDS_MAX).contains(&seconds) => seconds,
                _ => anyhow::bail!(
                    "invalid {REFRESH_REUSE_SECONDS_KEY}: {raw:?} (expected a whole number of seconds from 0 to {REFRESH_REUSE_SECONDS_MAX})"
                ),
            },
            Err(_) => REFRESH_REUSE_SECONDS_DEFAULT,
        };
        let refresh_reuse_window = Duration::seconds(refresh_reuse_seconds);
        let web_base_url = web_base_url(std::env::var(WEB_BASE_URL_KEY).ok().as_deref());
        let support_email_address =
            support_email_address(std::env::var(SUPPORT_EMAIL_ADDRESS_KEY).ok());
        let unsubscribe_secret =
            unsubscribe_secret(std::env::var(EMAIL_UNSUBSCRIBE_SECRET_KEY).ok().as_deref())?;
        Ok(Self {
            jwt_secret,
            database_url,
            bind_address,
            rust_log,
            rust_backtrace,
            allowed_origins,
            resend_api_key,
            resend_from_email,
            log_dir,
            min_client_version,
            access_token_lifetime,
            refresh_reuse_window,
            web_base_url,
            support_email_address,
            unsubscribe_secret,
        })
    }
}

/// The unsubscribe secret from `raw`, `None` when unset or blank, so a server without one starts
/// with unsubscribe off.
///
/// # Errors
///
/// A value that is set but too short.
fn unsubscribe_secret(raw: Option<&str>) -> anyhow::Result<Option<UnsubscribeSecret>> {
    raw.filter(|value| !value.trim().is_empty())
        .map(UnsubscribeSecret::new)
        .transpose()
        .with_context(|| format!("invalid {EMAIL_UNSUBSCRIBE_SECRET_KEY}"))
}

/// Whether a `zerver-admin` command sends mail, and so needs the Resend settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdminMail {
    /// It mails the account: `RESEND_API_KEY` and `RESEND_EMAIL_FROM` are required.
    Sends,
    /// It sends nothing, and reads no Resend setting.
    Silent,
}

/// Configuration for `zerver-admin`: only what its commands use.
///
/// Every command needs `DATABASE_URL`. A command that sends mail needs the Resend settings too,
/// read only under [`AdminMail::Sends`]. The web base URL and support address keep zerver's
/// defaults. No admin command mints a token or serves a request, so the JWT secret, bind address
/// and the rest of [`Config`] are never read.
pub struct AdminConfig {
    /// PostgreSQL connection URL (e.g., `"postgres://user:pass@host/db"`).
    pub database_url: String,

    /// Public web base URL for the links in the emails it sends. Defaults to zerver's.
    pub web_base_url: String,

    /// The support address, the default reply-to of its notices. Defaults to zerver's.
    pub support_email_address: String,

    /// The Resend settings, present under [`AdminMail::Sends`] only.
    pub mail: Option<AdminMailConfig>,

    /// Public API base URL, the host of one-click unsubscribe links. Defaults to the shared
    /// `site` constant.
    pub api_base_url: String,

    /// The secret that signs outreach unsubscribe links, when `EMAIL_UNSUBSCRIBE_SECRET` is set.
    pub unsubscribe_secret: Option<UnsubscribeSecret>,

    /// Where replies to the feedback email go, when `FEEDBACK_REPLY_TO` is set. No default.
    pub feedback_reply_to: Option<String>,
}

/// The Resend settings a `zerver-admin` command that sends mail reads.
pub struct AdminMailConfig {
    /// Resend API key for sending transactional email.
    pub resend_api_key: String,

    /// Sender address for outbound email (e.g. `"noreply@zwipe.net"`).
    pub resend_from_email: String,
}

/// Redacted: the database URL carries its password.
impl std::fmt::Debug for AdminConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminConfig")
            .field("database_url", &"REDACTED")
            .field("web_base_url", &self.web_base_url)
            .field("support_email_address", &self.support_email_address)
            .field("mail", &self.mail)
            .field("api_base_url", &self.api_base_url)
            .field("unsubscribe_secret", &self.unsubscribe_secret)
            .field("feedback_reply_to", &self.feedback_reply_to)
            .finish()
    }
}

/// Redacted: the Resend key is a secret.
impl std::fmt::Debug for AdminMailConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminMailConfig")
            .field("resend_api_key", &"REDACTED")
            .field("resend_from_email", &self.resend_from_email)
            .finish()
    }
}

impl AdminConfig {
    /// Loads the settings a command needs from the environment, after a `.env` file in the
    /// working directory if there is one.
    ///
    /// # Errors
    ///
    /// Returns an error if `DATABASE_URL` is missing, under [`AdminMail::Sends`] if
    /// `RESEND_API_KEY` or `RESEND_EMAIL_FROM` is, or if `EMAIL_UNSUBSCRIBE_SECRET` is set but too
    /// short.
    pub fn from_env(mail: AdminMail) -> anyhow::Result<Self> {
        dotenvy::dotenv().ok();
        Self::from_vars(|key| std::env::var(key).ok(), mail)
    }

    /// Loads the settings a command needs from `var`, which answers a variable's value by name.
    ///
    /// # Errors
    ///
    /// Returns an error if `DATABASE_URL` is missing, under [`AdminMail::Sends`] if
    /// `RESEND_API_KEY` or `RESEND_EMAIL_FROM` is, or if `EMAIL_UNSUBSCRIBE_SECRET` is set but too
    /// short.
    pub fn from_vars(
        var: impl Fn(&str) -> Option<String>,
        mail: AdminMail,
    ) -> anyhow::Result<Self> {
        let required =
            |key: &str| var(key).with_context(|| format!("failed to get variable from env: {key}"));
        let database_url = required(DATABASE_URL_KEY)?;
        let mail = match mail {
            AdminMail::Sends => Some(AdminMailConfig {
                resend_api_key: required(RESEND_API_KEY_KEY)?,
                resend_from_email: required(RESEND_EMAIL_FROM_KEY)?,
            }),
            AdminMail::Silent => None,
        };
        Ok(Self {
            database_url,
            web_base_url: web_base_url(var(WEB_BASE_URL_KEY).as_deref()),
            support_email_address: support_email_address(var(SUPPORT_EMAIL_ADDRESS_KEY)),
            mail,
            api_base_url: var(API_BASE_URL_KEY)
                .as_deref()
                .unwrap_or(API_BASE_URL_DEFAULT)
                .trim_end_matches('/')
                .to_owned(),
            unsubscribe_secret: unsubscribe_secret(var(EMAIL_UNSUBSCRIBE_SECRET_KEY).as_deref())?,
            feedback_reply_to: var(FEEDBACK_REPLY_TO_KEY).filter(|value| !value.trim().is_empty()),
        })
    }
}

/// The public web base URL from `raw`, zerver's default when unset, with no trailing slash.
fn web_base_url(raw: Option<&str>) -> String {
    raw.unwrap_or(WEB_BASE_URL_DEFAULT)
        .trim_end_matches('/')
        .to_string()
}

/// The support address from `raw`, zerver's default when unset.
fn support_email_address(raw: Option<String>) -> String {
    raw.unwrap_or_else(|| SUPPORT_EMAIL_ADDRESS_DEFAULT.to_string())
}

/// Minimal configuration for the `zervice` sync binary.
///
/// Zervice only talks to Postgres and writes logs; it must not require (or
/// even be offered) JWT/Resend/email secrets. Keep this to exactly what the
/// sync pipeline needs; the systemd unit feeds it `/etc/zwipe/zervice.env`.
pub struct ZerviceConfig {
    /// PostgreSQL connection URL (e.g., `"postgres://user:pass@host/db"`).
    pub database_url: String,

    /// Tracing filter directive(s), fed to `tracing_subscriber::EnvFilter`.
    pub rust_log: String,

    /// Directory for rolling log files. Defaults to `/var/log/zwipe` if not set.
    pub log_dir: String,

    /// Dead-man's-switch ping URL (healthchecks.io), hit after an all-steps-ok
    /// run. Optional: unset (dev runs) means no ping, and the alerting is
    /// silence-based on the receiving side; the `OnFailure=` email covers
    /// "ran and failed", this covers "never ran at all".
    pub healthcheck_ping_url: Option<String>,

    /// Whether the printing removal applies its plan (`PRINTING_REMOVAL=on`). Off by default: the
    /// step logs what it would remove until Scotty has read a preview and switches it on.
    pub printing_removal: bool,

    /// Whether the run is a dry run (`ZERVICE_DRY_RUN=true`): its steps preview their changes and
    /// write none, whatever `PRINTING_REMOVAL` says.
    pub dry_run: bool,
}

/// Redacted: the database URL carries its password, and the ping URL's path
/// is the check's only credential.
impl std::fmt::Debug for ZerviceConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ZerviceConfig")
            .field("database_url", &"REDACTED")
            .field("rust_log", &self.rust_log)
            .field("log_dir", &self.log_dir)
            .field(
                "healthcheck_ping_url",
                &self.healthcheck_ping_url.as_ref().map(|_| "REDACTED"),
            )
            .field("printing_removal", &self.printing_removal)
            .field("dry_run", &self.dry_run)
            .finish()
    }
}

impl ZerviceConfig {
    /// Loads zervice configuration from environment variables.
    ///
    /// Deliberately no `dotenvy` auto-load: it reads whatever `.env` sits in
    /// the working directory, which in a checkout is zerver's full-secret one.
    /// Systemd supplies the env via `EnvironmentFile=`; local runs export the
    /// vars explicitly.
    ///
    /// # Errors
    ///
    /// Returns an error if `DATABASE_URL` or `RUST_LOG` is missing.
    pub fn from_env() -> anyhow::Result<Self> {
        let database_url = env_var_by_key(DATABASE_URL_KEY)?;
        let rust_log = env_var_by_key(RUST_LOG_KEY)?;
        let log_dir = std::env::var(LOG_DIR_KEY).unwrap_or_else(|_| LOG_DIR_DEFAULT.to_string());
        let healthcheck_ping_url = std::env::var(HEALTHCHECK_PING_URL_KEY).ok();
        let printing_removal = setting_is(PRINTING_REMOVAL_KEY, "on");
        let dry_run = setting_is(ZERVICE_DRY_RUN_KEY, "true");
        Ok(Self {
            database_url,
            rust_log,
            log_dir,
            healthcheck_ping_url,
            printing_removal,
            dry_run,
        })
    }
}

/// Whether the environment variable `key` is set to `on_value`, in any case and without
/// surrounding spaces. Unset or anything else is `false`, the safe side for a switch that writes.
fn setting_is(key: &str, on_value: &str) -> bool {
    std::env::var(key).is_ok_and(|value| value.trim().eq_ignore_ascii_case(on_value))
}

/// Retrieves an environment variable by key with a descriptive error on failure.
fn env_var_by_key(key: &str) -> anyhow::Result<String> {
    std::env::var(key).context(format!("failed to get variable from env: {key}"))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    /// A lookup over `vars` alone.
    fn vars(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let vars: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        move |key| vars.get(key).cloned()
    }

    #[test]
    fn a_silent_admin_command_needs_only_the_database_url() {
        let config = AdminConfig::from_vars(
            vars(&[("DATABASE_URL", "postgres:///z")]),
            AdminMail::Silent,
        )
        .unwrap();
        assert_eq!(config.database_url, "postgres:///z");
        assert!(config.mail.is_none());
        assert_eq!(
            config.web_base_url,
            WEB_BASE_URL_DEFAULT.trim_end_matches('/')
        );
        assert_eq!(config.support_email_address, SUPPORT_EMAIL_ADDRESS_DEFAULT);
    }

    #[test]
    fn an_admin_command_that_sends_mail_needs_the_resend_settings() {
        let err =
            AdminConfig::from_vars(vars(&[("DATABASE_URL", "postgres:///z")]), AdminMail::Sends)
                .unwrap_err();
        assert!(err.to_string().contains(RESEND_API_KEY_KEY), "{err}");

        let config = AdminConfig::from_vars(
            vars(&[
                ("DATABASE_URL", "postgres:///z"),
                ("RESEND_API_KEY", "re_key"),
                ("RESEND_EMAIL_FROM", "noreply@test.local"),
                ("WEB_BASE_URL", "https://example.test/"),
                ("SUPPORT_EMAIL_ADDRESS", "help@test.local"),
            ]),
            AdminMail::Sends,
        )
        .unwrap();
        let mail = config.mail.unwrap();
        assert_eq!(mail.resend_api_key, "re_key");
        assert_eq!(mail.resend_from_email, "noreply@test.local");
        assert_eq!(config.web_base_url, "https://example.test");
        assert_eq!(config.support_email_address, "help@test.local");
    }

    #[test]
    fn every_admin_command_needs_the_database_url() {
        for mail in [AdminMail::Silent, AdminMail::Sends] {
            let err = AdminConfig::from_vars(
                vars(&[
                    ("RESEND_API_KEY", "k"),
                    ("RESEND_EMAIL_FROM", "f@test.local"),
                ]),
                mail,
            )
            .unwrap_err();
            assert!(err.to_string().contains(DATABASE_URL_KEY), "{err}");
        }
    }

    #[test]
    fn the_debug_output_hides_the_database_url_and_the_resend_key() {
        let config = AdminConfig::from_vars(
            vars(&[
                ("DATABASE_URL", "postgres://u:hunter2@h/z"),
                ("RESEND_API_KEY", "re_secret"),
                ("RESEND_EMAIL_FROM", "f@test.local"),
            ]),
            AdminMail::Sends,
        )
        .unwrap();
        let debug = format!("{config:?}");
        assert!(
            !debug.contains("hunter2") && !debug.contains("re_secret"),
            "{debug}"
        );
    }

    #[test]
    fn the_outreach_settings_are_off_when_unset_or_blank() {
        for value in [None, Some(""), Some("  ")] {
            let mut pairs = vec![("DATABASE_URL", "postgres:///z")];
            if let Some(value) = value {
                pairs.push(("EMAIL_UNSUBSCRIBE_SECRET", value));
                pairs.push(("FEEDBACK_REPLY_TO", value));
            }
            let config = AdminConfig::from_vars(vars(&pairs), AdminMail::Silent).unwrap();
            assert!(config.unsubscribe_secret.is_none(), "{value:?}");
            assert!(config.feedback_reply_to.is_none(), "{value:?}");
        }
        assert!(unsubscribe_secret(None).unwrap().is_none());
        assert!(unsubscribe_secret(Some("")).unwrap().is_none());
    }

    #[test]
    fn a_short_unsubscribe_secret_is_refused() {
        let err = AdminConfig::from_vars(
            vars(&[
                ("DATABASE_URL", "postgres:///z"),
                ("EMAIL_UNSUBSCRIBE_SECRET", "short"),
            ]),
            AdminMail::Silent,
        )
        .unwrap_err();
        assert!(
            err.to_string().contains("EMAIL_UNSUBSCRIBE_SECRET"),
            "{err}"
        );
        let config = AdminConfig::from_vars(
            vars(&[
                ("DATABASE_URL", "postgres:///z"),
                ("EMAIL_UNSUBSCRIBE_SECRET", &"s".repeat(32)),
                ("FEEDBACK_REPLY_TO", "me@test.local"),
                ("API_BASE_URL", "https://api.example.test/"),
            ]),
            AdminMail::Silent,
        )
        .unwrap();
        assert!(config.unsubscribe_secret.is_some());
        assert_eq!(config.feedback_reply_to.as_deref(), Some("me@test.local"));
        assert_eq!(config.api_base_url, "https://api.example.test");
    }
}
