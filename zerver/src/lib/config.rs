//! Application configuration loaded from environment variables.
//!
//! Uses [`dotenvy`] to load `.env` files, with all configuration values
//! required at startup. Missing or invalid values cause immediate failure
//! with descriptive error messages.

use anyhow::Context;
use axum::http::HeaderValue;
use chrono::Duration;

use crate::domain::auth::models::access_token::JwtSecret;
use crate::domain::outreach::models::unsubscribe::UnsubscribeSecret;
use crate::domain::tune::models::Audience;
use crate::domain::tune::ports::{Checking, Effort, Efforts};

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

/// Environment variable key for the public API base URL, the host of the one-click unsubscribe
/// links zerver-admin puts in outreach email.
const API_BASE_URL_KEY: &str = "API_BASE_URL";

/// Default public API base URL: the shared `site` constant.
const API_BASE_URL_DEFAULT: &str = zwipe_core::domain::site::API_BASE;

/// Environment variable key for the Anthropic API key. Unset or blank, Tune is off.
const ANTHROPIC_API_KEY_KEY: &str = "ANTHROPIC_API_KEY";

/// Environment variable key for the model Tune asks.
const WORKSHOP_MODEL_KEY: &str = "WORKSHOP_MODEL";

/// Default Tune model: the owner's pick, about a fifth of a cent a run.
const WORKSHOP_MODEL_DEFAULT: &str = "claude-sonnet-5-6";

/// Environment variable key for the fresh Tune runs one account gets per UTC day.
const WORKSHOP_DAILY_RUNS_KEY: &str = "WORKSHOP_DAILY_RUNS";

/// Default fresh Tune runs per account per UTC day.
const WORKSHOP_DAILY_RUNS_DEFAULT: u32 = 3;

/// Environment variable key for what every account's Tune runs together may cost per UTC month,
/// in whole US dollars.
const WORKSHOP_MONTHLY_USD_KEY: &str = "WORKSHOP_MONTHLY_USD";

/// Default monthly Tune cap, in whole US dollars.
const WORKSHOP_MONTHLY_USD_DEFAULT: u32 = 100;

/// Environment variable key for how hard the model works on a Cuts run's proposal.
const WORKSHOP_PROPOSE_EFFORT_KEY: &str = "WORKSHOP_PROPOSE_EFFORT";

/// Environment variable key for how hard the model works on each check of a Cuts run.
const WORKSHOP_VERIFY_EFFORT_KEY: &str = "WORKSHOP_VERIFY_EFFORT";

/// Environment variable key for how long Tune stays down after the AI provider refuses a call
/// for the account's own standing, in seconds.
const WORKSHOP_DOWN_SECONDS_KEY: &str = "WORKSHOP_DOWN_SECONDS";

/// Default time Tune stays down after such a refusal: five minutes.
const WORKSHOP_DOWN_SECONDS_DEFAULT: u32 = 300;

/// Environment variable key for the address that hears of the day's first such refusal, and
/// when the free daily runs fall.
const WORKSHOP_OPERATOR_EMAIL_KEY: &str = "WORKSHOP_OPERATOR_EMAIL";

/// Environment variable key for which advisor Tune asks. Unset, it is the real model.
const WORKSHOP_VERIFY_KEY: &str = "WORKSHOP_VERIFY";

/// The value of `WORKSHOP_VERIFY` that has a model check each cut.
const WORKSHOP_VERIFY_ON: &str = "on";

/// The value of `WORKSHOP_VERIFY` that shows each cut the code's checks keep.
const WORKSHOP_VERIFY_OFF: &str = "off";

/// Environment variable for the model that checks each cut and that a refused run falls back to.
const WORKSHOP_VERIFY_MODEL_KEY: &str = "WORKSHOP_VERIFY_MODEL";

/// The checking model when `WORKSHOP_VERIFY_MODEL` is unset.
const WORKSHOP_VERIFY_MODEL_DEFAULT: &str = "claude-haiku-5-5";

const WORKSHOP_ADVISOR_KEY: &str = "WORKSHOP_ADVISOR";

/// The one value `WORKSHOP_ADVISOR` takes: the scripted advisor, for local work.
const WORKSHOP_ADVISOR_SCRIPTED: &str = "scripted";

/// Environment variable key for who Tune is open to. Unset, it is accounts with a grant.
const WORKSHOP_ACCESS_KEY: &str = "WORKSHOP_ACCESS";

/// Environment variable key for the state the scripted advisor shows.
const WORKSHOP_SCRIPTED_STATE_KEY: &str = "WORKSHOP_SCRIPTED_STATE";

/// What the scripted advisor makes every request for cuts end in, so each screen can be seen
/// without a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScriptedState {
    /// A few of the deck's own cards as cuts.
    #[default]
    Cuts,
    /// A finished run that found nothing to cut.
    ZeroCuts,
    /// A run that shows one cut, then fails while checking the rest. A run that checks no cut
    /// ends on that one cut.
    Failed,
    /// The account has used today's runs.
    NoRunsLeft,
    /// The month's spend has reached its cap.
    Paused,
    /// The model's service refuses every call, as with no credit left: the first run fails as
    /// that kind of failure and Tune is down for `WORKSHOP_DOWN_SECONDS` after it.
    Down,
}

impl ScriptedState {
    /// Every state with the name `WORKSHOP_SCRIPTED_STATE` takes for it.
    const NAMES: [(&'static str, Self); 6] = [
        ("cuts", Self::Cuts),
        ("zero_cuts", Self::ZeroCuts),
        ("failed", Self::Failed),
        ("no_runs_left", Self::NoRunsLeft),
        ("paused", Self::Paused),
        ("down", Self::Down),
    ];
}

/// Tune's settings. Edit `.env` and restart; no deploy.
#[derive(Clone, PartialEq, Eq)]
pub struct TuneConfig {
    /// The Anthropic API key (`ANTHROPIC_API_KEY`). `None` when unset or blank: Tune is off and
    /// no model is ever called.
    pub anthropic_api_key: Option<String>,
    /// The model that proposes a Cuts run's cuts (`WORKSHOP_MODEL`). Defaults to
    /// `claude-sonnet-5-6`.
    pub model: String,
    /// Whether a model checks each cut before it is shown (`WORKSHOP_VERIFY`: `on`, or `off`, the
    /// default), and the model that does (`WORKSHOP_VERIFY_MODEL`, default `claude-haiku-5-5`),
    /// which is also the one a run falls back to, with a check of each cut, when the proposing
    /// model refuses.
    pub checking: Checking,
    /// Fresh runs one account gets per UTC day across every Tune feature (`WORKSHOP_DAILY_RUNS`),
    /// unless its grant carries a number of its own. Defaults to 3.
    pub daily_runs: u32,
    /// What every account's runs together may cost per UTC month, in whole US dollars
    /// (`WORKSHOP_MONTHLY_USD`). Past it Tune is paused until next month. Defaults to 100.
    pub monthly_usd: u32,
    /// How hard the model works on a Cuts run's proposal (`WORKSHOP_PROPOSE_EFFORT`, default `low`)
    /// and on each cut's check (`WORKSHOP_VERIFY_EFFORT`, default `medium`): `low`, `medium` or
    /// `high`. Lower is faster and cheaper.
    pub efforts: Efforts,
    /// Who Tune is open to (`WORKSHOP_ACCESS`): `granted`, the default, for accounts with a live
    /// `tune` grant only, or `everyone`.
    pub audience: Audience,
    /// The scripted advisor's state when `WORKSHOP_ADVISOR=scripted` (`WORKSHOP_SCRIPTED_STATE`,
    /// default `cuts`), and `None` when Tune asks the real model. Local work only: a release
    /// build refuses it, and so does a server that also has an API key.
    pub scripted: Option<ScriptedState>,
    /// How long Tune stays down after the AI provider refuses a call for the account's credit,
    /// billing, key or permissions (`WORKSHOP_DOWN_SECONDS`, default 300). Each further refusal
    /// starts it again.
    pub down_for: std::time::Duration,
    /// Where the first such refusal of a UTC day is mailed, and that spending ran ahead and the
    /// free daily runs fell (`WORKSHOP_OPERATOR_EMAIL`). `None` when unset or blank: nothing is
    /// mailed and both are only logged.
    pub operator_email: Option<String>,
}

/// Redacted: the API key is a secret.
impl std::fmt::Debug for TuneConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TuneConfig")
            .field(
                "anthropic_api_key",
                &self.anthropic_api_key.as_ref().map(|_| "REDACTED"),
            )
            .field("model", &self.model)
            .field("checking", &self.checking)
            .field("daily_runs", &self.daily_runs)
            .field("monthly_usd", &self.monthly_usd)
            .field("efforts", &self.efforts)
            .field("audience", &self.audience)
            .field("scripted", &self.scripted)
            .field("down_for", &self.down_for)
            .field("operator_email", &self.operator_email)
            .finish()
    }
}

impl TuneConfig {
    /// Tune's settings from `var`, which answers a variable's value by name.
    ///
    /// # Errors
    ///
    /// Returns an error if `WORKSHOP_DAILY_RUNS`, `WORKSHOP_MONTHLY_USD` or `WORKSHOP_DOWN_SECONDS` is set to anything but a
    /// whole number, if `WORKSHOP_PROPOSE_EFFORT`, `WORKSHOP_VERIFY_EFFORT`, `WORKSHOP_VERIFY`, `WORKSHOP_ACCESS`,
    /// `WORKSHOP_ADVISOR` or `WORKSHOP_SCRIPTED_STATE` holds a value it doesn't take,
    /// or if `WORKSHOP_ADVISOR=scripted` is set in a release build or beside `ANTHROPIC_API_KEY`.
    pub fn from_vars(var: impl Fn(&str) -> Option<String>) -> anyhow::Result<Self> {
        Self::from_vars_in(var, cfg!(debug_assertions))
    }

    /// [`Self::from_vars`] for a build that is a debug build or not, as `debug_build` says.
    fn from_vars_in(
        var: impl Fn(&str) -> Option<String>,
        debug_build: bool,
    ) -> anyhow::Result<Self> {
        let set = |key: &str| {
            var(key)
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        let whole = |key: &str, default: u32| match set(key) {
            Some(raw) => raw
                .parse::<u32>()
                .with_context(|| format!("invalid {key}: {raw:?} (expected a whole number)")),
            None => Ok(default),
        };
        let anthropic_api_key = set(ANTHROPIC_API_KEY_KEY);
        let scripted = match set(WORKSHOP_ADVISOR_KEY) {
            None => None,
            Some(advisor) if advisor == WORKSHOP_ADVISOR_SCRIPTED => {
                anyhow::ensure!(
                    debug_build,
                    "{WORKSHOP_ADVISOR_KEY}={WORKSHOP_ADVISOR_SCRIPTED} is for local work: a release build refuses it"
                );
                anyhow::ensure!(
                    anthropic_api_key.is_none(),
                    "{WORKSHOP_ADVISOR_KEY}={WORKSHOP_ADVISOR_SCRIPTED} and {ANTHROPIC_API_KEY_KEY} are both set: unset one"
                );
                let state = match set(WORKSHOP_SCRIPTED_STATE_KEY) {
                    None => ScriptedState::default(),
                    Some(name) => ScriptedState::NAMES
                        .into_iter()
                        .find(|(known, _)| *known == name)
                        .map(|(_, state)| state)
                        .with_context(|| {
                            format!(
                                "invalid {WORKSHOP_SCRIPTED_STATE_KEY}: {name:?} (expected cuts, zero_cuts, failed, no_runs_left, paused or down)"
                            )
                        })?,
                };
                Some(state)
            }
            Some(other) => anyhow::bail!(
                "invalid {WORKSHOP_ADVISOR_KEY}: {other:?} (expected {WORKSHOP_ADVISOR_SCRIPTED}, or unset for the real model)"
            ),
        };
        let effort = |key: &str, default: Effort| match set(key) {
            Some(name) => Effort::ALL
                .into_iter()
                .find(|effort| effort.as_str() == name)
                .with_context(|| format!("invalid {key}: {name:?} (expected low, medium or high)")),
            None => Ok(default),
        };
        let defaults = Efforts::default();
        let efforts = Efforts {
            propose: effort(WORKSHOP_PROPOSE_EFFORT_KEY, defaults.propose)?,
            verify: effort(WORKSHOP_VERIFY_EFFORT_KEY, defaults.verify)?,
        };
        let each_cut = match set(WORKSHOP_VERIFY_KEY) {
            None => false,
            Some(value) if value == WORKSHOP_VERIFY_OFF => false,
            Some(value) if value == WORKSHOP_VERIFY_ON => true,
            Some(other) => anyhow::bail!(
                "invalid {WORKSHOP_VERIFY_KEY}: {other:?} (expected {WORKSHOP_VERIFY_ON} or {WORKSHOP_VERIFY_OFF})"
            ),
        };
        let checking = Checking {
            each_cut,
            model: set(WORKSHOP_VERIFY_MODEL_KEY)
                .unwrap_or_else(|| WORKSHOP_VERIFY_MODEL_DEFAULT.to_owned()),
        };
        let audience = match set(WORKSHOP_ACCESS_KEY) {
            Some(name) => Audience::ALL
                .into_iter()
                .find(|audience| audience.as_str() == name)
                .with_context(|| {
                    format!(
                        "invalid {WORKSHOP_ACCESS_KEY}: {name:?} (expected granted or everyone)"
                    )
                })?,
            None => Audience::default(),
        };
        Ok(Self {
            anthropic_api_key,
            efforts,
            checking,
            audience,
            model: set(WORKSHOP_MODEL_KEY).unwrap_or_else(|| WORKSHOP_MODEL_DEFAULT.to_owned()),
            daily_runs: whole(WORKSHOP_DAILY_RUNS_KEY, WORKSHOP_DAILY_RUNS_DEFAULT)?,
            monthly_usd: whole(WORKSHOP_MONTHLY_USD_KEY, WORKSHOP_MONTHLY_USD_DEFAULT)?,
            scripted,
            down_for: std::time::Duration::from_secs(u64::from(whole(
                WORKSHOP_DOWN_SECONDS_KEY,
                WORKSHOP_DOWN_SECONDS_DEFAULT,
            )?)),
            operator_email: set(WORKSHOP_OPERATOR_EMAIL_KEY),
        })
    }
}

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

    /// Tune's settings: the Anthropic key that turns it on, its model and its limits.
    pub tune: TuneConfig,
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
            .field("access_token_lifetime", &self.access_token_lifetime)
            .field("refresh_reuse_window", &self.refresh_reuse_window)
            .field("web_base_url", &self.web_base_url)
            .field("support_email_address", &self.support_email_address)
            .field("unsubscribe_secret", &self.unsubscribe_secret)
            .field("tune", &self.tune)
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
        let tune = TuneConfig::from_vars(|key| std::env::var(key).ok())?;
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
            access_token_lifetime,
            refresh_reuse_window,
            web_base_url,
            support_email_address,
            unsubscribe_secret,
            tune,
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
    fn the_unsubscribe_secret_is_off_when_unset_or_blank() {
        for value in [None, Some(""), Some("  ")] {
            let mut pairs = vec![("DATABASE_URL", "postgres:///z")];
            if let Some(value) = value {
                pairs.push(("EMAIL_UNSUBSCRIBE_SECRET", value));
            }
            let config = AdminConfig::from_vars(vars(&pairs), AdminMail::Silent).unwrap();
            assert!(config.unsubscribe_secret.is_none(), "{value:?}");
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
                ("API_BASE_URL", "https://api.example.test/"),
            ]),
            AdminMail::Silent,
        )
        .unwrap();
        assert!(config.unsubscribe_secret.is_some());
        assert_eq!(config.api_base_url, "https://api.example.test");
    }

    #[test]
    fn tune_is_off_without_a_key_and_keeps_its_defaults() {
        for key in [None, Some(""), Some("  ")] {
            let pairs: Vec<(&str, &str)> = key
                .map(|key| ("ANTHROPIC_API_KEY", key))
                .into_iter()
                .collect();
            let tune = TuneConfig::from_vars(vars(&pairs)).unwrap();
            assert_eq!(tune.anthropic_api_key, None, "{key:?}");
            assert_eq!(tune.model, "claude-sonnet-5-6");
            assert_eq!(
                tune.checking,
                Checking {
                    each_cut: false,
                    model: "claude-haiku-5-5".to_owned()
                }
            );
            assert_eq!(tune.daily_runs, 3);
            assert_eq!(tune.monthly_usd, 100);
            assert_eq!(
                (tune.efforts.propose, tune.efforts.verify),
                (Effort::Low, Effort::Medium)
            );
        }
    }

    #[test]
    fn the_check_of_each_cut_and_its_model_are_settings() {
        let checking =
            |pairs: &[(&str, &str)]| TuneConfig::from_vars(vars(pairs)).map(|tune| tune.checking);
        let haiku_arm = checking(&[
            ("WORKSHOP_MODEL", "claude-haiku-5-5"),
            ("WORKSHOP_VERIFY", "on"),
        ]);
        assert_eq!(
            haiku_arm.unwrap(),
            Checking {
                each_cut: true,
                model: "claude-haiku-5-5".to_owned()
            }
        );
        let other = checking(&[
            ("WORKSHOP_VERIFY", " off "),
            ("WORKSHOP_VERIFY_MODEL", "some-model"),
        ]);
        assert_eq!(
            other.unwrap(),
            Checking {
                each_cut: false,
                model: "some-model".to_owned()
            }
        );
        let err = checking(&[("WORKSHOP_VERIFY", "yes")]).unwrap_err();
        assert!(err.to_string().contains("WORKSHOP_VERIFY"), "{err}");
    }

    #[test]
    fn tune_reads_its_settings_and_hides_its_key() {
        let tune = TuneConfig::from_vars(vars(&[
            ("ANTHROPIC_API_KEY", " not-a-real-key "),
            ("WORKSHOP_MODEL", "claude-sonnet-5-6"),
            ("WORKSHOP_DAILY_RUNS", "5"),
            ("WORKSHOP_MONTHLY_USD", "20"),
        ]))
        .unwrap();
        assert_eq!(tune.anthropic_api_key.as_deref(), Some("not-a-real-key"));
        assert_eq!(tune.model, "claude-sonnet-5-6");
        assert_eq!((tune.daily_runs, tune.monthly_usd), (5, 20));
        assert!(!format!("{tune:?}").contains("not-a-real-key"));

        let err = TuneConfig::from_vars(vars(&[("WORKSHOP_DAILY_RUNS", "three")])).unwrap_err();
        assert!(err.to_string().contains("WORKSHOP_DAILY_RUNS"), "{err}");
    }

    #[test]
    fn tune_is_open_to_granted_accounts_unless_the_setting_says_everyone() {
        let audience =
            |pairs: &[(&str, &str)]| TuneConfig::from_vars(vars(pairs)).map(|tune| tune.audience);
        assert_eq!(audience(&[]).unwrap(), Audience::Granted);
        assert_eq!(
            audience(&[("WORKSHOP_ACCESS", " ")]).unwrap(),
            Audience::Granted
        );
        assert_eq!(
            audience(&[("WORKSHOP_ACCESS", "granted")]).unwrap(),
            Audience::Granted
        );
        assert_eq!(
            audience(&[("WORKSHOP_ACCESS", " everyone ")]).unwrap(),
            Audience::Everyone
        );
        for bad in ["all", "Everyone", "true"] {
            let err = audience(&[("WORKSHOP_ACCESS", bad)])
                .unwrap_err()
                .to_string();
            assert!(err.contains("WORKSHOP_ACCESS"), "{err}");
            assert!(err.contains("granted or everyone"), "{err}");
        }
    }

    #[test]
    fn tune_reads_how_hard_each_kind_of_call_works() {
        let tune = TuneConfig::from_vars(vars(&[
            ("WORKSHOP_PROPOSE_EFFORT", "medium"),
            ("WORKSHOP_VERIFY_EFFORT", " high "),
        ]))
        .unwrap();
        assert_eq!(
            (tune.efforts.propose, tune.efforts.verify),
            (Effort::Medium, Effort::High)
        );
        for key in ["WORKSHOP_PROPOSE_EFFORT", "WORKSHOP_VERIFY_EFFORT"] {
            let err = TuneConfig::from_vars(vars(&[(key, "max")])).unwrap_err();
            assert!(err.to_string().contains(key), "{err}");
            assert!(err.to_string().contains("low, medium or high"), "{err}");
        }
    }

    #[test]
    fn the_scripted_advisor_is_for_debug_builds_with_no_key() {
        let scripted = |pairs: &[(&str, &str)], debug_build: bool| {
            TuneConfig::from_vars_in(vars(pairs), debug_build).map(|tune| tune.scripted)
        };
        assert_eq!(scripted(&[], true).unwrap(), None);
        assert_eq!(
            scripted(&[("WORKSHOP_ADVISOR", "scripted")], true).unwrap(),
            Some(ScriptedState::Cuts)
        );
        for (name, state) in ScriptedState::NAMES {
            let pairs = [
                ("WORKSHOP_ADVISOR", "scripted"),
                ("WORKSHOP_SCRIPTED_STATE", name),
            ];
            assert_eq!(scripted(&pairs, true).unwrap(), Some(state), "{name}");
        }
        assert_eq!(
            scripted(&[("WORKSHOP_SCRIPTED_STATE", "paused")], true).unwrap(),
            None,
            "a state alone turns nothing on"
        );

        let refused = [
            (
                vec![("WORKSHOP_ADVISOR", "scripted")],
                false,
                "release build",
            ),
            (
                vec![
                    ("WORKSHOP_ADVISOR", "scripted"),
                    ("ANTHROPIC_API_KEY", "not-a-real-key"),
                ],
                true,
                "both set",
            ),
            (
                vec![("WORKSHOP_ADVISOR", "fake")],
                true,
                "invalid WORKSHOP_ADVISOR",
            ),
            (
                vec![
                    ("WORKSHOP_ADVISOR", "scripted"),
                    ("WORKSHOP_SCRIPTED_STATE", "broken"),
                ],
                true,
                "invalid WORKSHOP_SCRIPTED_STATE",
            ),
        ];
        for (pairs, debug_build, expected) in refused {
            let err = scripted(&pairs, debug_build).unwrap_err().to_string();
            assert!(err.contains(expected), "{err}");
            assert!(!err.contains("not-a-real-key"), "{err}");
        }
    }

    #[test]
    fn the_down_window_defaults_to_five_minutes_and_the_operator_to_nobody() {
        let tune = TuneConfig::from_vars_in(vars(&[]), true).unwrap();
        assert_eq!(tune.down_for, std::time::Duration::from_secs(300));
        assert_eq!(tune.operator_email, None);

        let pairs = [
            ("WORKSHOP_DOWN_SECONDS", "45"),
            ("WORKSHOP_OPERATOR_EMAIL", "ops@example.com"),
        ];
        let tune = TuneConfig::from_vars_in(vars(&pairs), true).unwrap();
        assert_eq!(tune.down_for, std::time::Duration::from_secs(45));
        assert_eq!(tune.operator_email.as_deref(), Some("ops@example.com"));

        let err = TuneConfig::from_vars_in(vars(&[("WORKSHOP_DOWN_SECONDS", "soon")]), true)
            .unwrap_err()
            .to_string();
        assert!(err.contains("WORKSHOP_DOWN_SECONDS"), "{err}");
    }

    #[test]
    fn a_blank_operator_address_is_nobody() {
        let pairs = [("WORKSHOP_OPERATOR_EMAIL", " ")];
        let tune = TuneConfig::from_vars_in(vars(&pairs), true).unwrap();
        assert_eq!(tune.operator_email, None, "blank is unset");
    }

    #[test]
    fn the_scripted_advisor_can_play_a_provider_that_is_down() {
        let pairs = [
            ("WORKSHOP_ADVISOR", "scripted"),
            ("WORKSHOP_SCRIPTED_STATE", "down"),
        ];
        let tune = TuneConfig::from_vars_in(vars(&pairs), true).unwrap();
        assert_eq!(tune.scripted, Some(ScriptedState::Down));
    }
}
