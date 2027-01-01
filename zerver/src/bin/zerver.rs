//! zerver: the Zwipe HTTP API, logging to stdout and a daily rolling file.

use std::sync::Arc;

use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use zwipe::config::{Config, ScriptedState};
use zwipe::domain::tune::models::{Limits, Settings};
use zwipe::domain::tune::ports::{DeckAdvisor, Operator};
use zwipe::domain::{access, auth, card, deck, health, metrics, outreach, tune, user};
use zwipe::inbound::http::{HttpServer, HttpServerConfig};
use zwipe::outbound::anthropic::Anthropic;
use zwipe::outbound::resend::Resend;
use zwipe::outbound::scripted_advisor::dev::DevAdvisor;
use zwipe::outbound::sqlx::postgres::{Jit, Postgres};
use zwipe_core::domain::logo;

/// Daily log files kept; the appender deletes older ones.
const MAX_LOG_FILES: usize = 30;

/// Returning the error prints it to stderr and exits nonzero, so systemd's `Restart=on-failure`
/// fires.
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    logo::Zerver::print();
    run().await
}

async fn run() -> anyhow::Result<()> {
    let config: Config = Config::from_env()?;

    // EnvFilter::try_from_default_env() reads RUST_LOG directly from the process env;
    // when unset/invalid we fall back to the directive string loaded via Config (read
    // from .env). ONE filter, attached globally to the registry; a per-layer EnvFilter
    // copy on each fmt layer silently DROPS events (incl. errors) once the directive
    // set has per-target entries, and both sinks want identical filtering anyway.
    let env_filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(&config.rust_log));

    std::fs::create_dir_all(&config.log_dir)
        .map_err(|e| anyhow::anyhow!("failed to create log directory: {e}"))?;

    // Rolling daily log file: $LOG_DIR/zerver.YYYY-MM-DD.log (default: /var/log/zwipe)
    let file_appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("zerver")
        .filename_suffix("log")
        .max_log_files(MAX_LOG_FILES)
        .build(&config.log_dir)
        .map_err(|e| anyhow::anyhow!("failed to build log file appender: {e}"))?;

    let (non_blocking, _guard) = tracing_appender::non_blocking(file_appender);

    tracing_subscriber::registry()
        .with(env_filter)
        .with(tracing_subscriber::fmt::layer())
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(non_blocking)
                .with_ansi(false),
        )
        .init();
    tracing::info!("zerver running v{}", env!("CARGO_PKG_VERSION"));
    let db = Postgres::new(&config.database_url, Jit::Off)
        .await?
        .with_refresh_reuse_window(config.refresh_reuse_window);
    let resend: Arc<Resend> =
        Arc::new(Resend::new(config.resend_api_key, config.resend_from_email));
    let auth_service = auth::services::Service::new(
        db.clone(),
        db.clone(),
        Arc::<Resend>::clone(&resend),
        config.jwt_secret,
        config.access_token_lifetime,
        config.web_base_url.clone(),
        config.support_email_address,
    );
    let user_service = user::services::Service::new(db.clone());
    let health_service = health::services::Service::new(db.clone());
    let card_service = card::services::Service::new(db.clone());
    let deck_service = deck::services::Service::new(db.clone(), db.clone());
    let metrics_service = metrics::services::Service::new(db.clone());
    if config.unsubscribe_secret.is_none() {
        tracing::warn!("EMAIL_UNSUBSCRIBE_SECRET is unset: unsubscribe links answer 500");
    }
    let outreach_service = outreach::services::Service::new(db.clone(), config.unsubscribe_secret);
    let advisor = tune_advisor(config.tune.anthropic_api_key.as_ref(), config.tune.scripted);
    let pace_owner = config.tune.alert_email.map(|address| Operator {
        sender: Arc::<Resend>::clone(&resend),
        address,
    });
    let tune_service = tune::services::Service::new(
        db.clone(),
        deck_service.clone(),
        db.clone(),
        access::services::Service::new(db.clone()),
        advisor,
        Settings {
            model: config.tune.model,
            checking: config.tune.checking,
            limits: tune_limits(
                config.tune.scripted,
                config.tune.daily_runs,
                config.tune.monthly_usd,
            ),
            efforts: config.tune.efforts,
            audience: config.tune.audience,
            down_for: config.tune.down_for,
        },
        config.tune.operator_email.map(|address| Operator {
            sender: resend,
            address,
        }),
    )
    .with_pace_alerts(pace_owner);
    tune_service.fail_lost_runs().await;
    tune_service.note_pace_at_start().await;
    // On its own task: the server takes requests while the cards Adds picks from are read.
    let warming = tune_service.clone();
    tokio::spawn(async move { warming.warm_adds().await });
    let server_config = HttpServerConfig {
        bind_address: &config.bind_address,
        allowed_origins: config.allowed_origins,
        web_base_url: config.web_base_url,
        outreach_service,
        tune_service,
    };
    let http_server = HttpServer::new(
        auth_service,
        user_service,
        health_service,
        card_service,
        deck_service,
        metrics_service,
        server_config,
    )
    .await?;
    http_server.run().await
}

/// The limits Tune runs under: the configured ones, except that the two scripted states the
/// advisor can't cause are limits already used up.
fn tune_limits(scripted: Option<ScriptedState>, daily_runs: u32, monthly_usd: u32) -> Limits {
    match scripted {
        Some(ScriptedState::NoRunsLeft) => Limits::new(0, monthly_usd),
        Some(ScriptedState::Paused) => Limits::new(daily_runs, 0),
        Some(
            ScriptedState::Cuts
            | ScriptedState::ZeroCuts
            | ScriptedState::Failed
            | ScriptedState::Down,
        )
        | None => Limits::new(daily_runs, monthly_usd),
    }
}

/// Who Tune asks: the real model with a key, the script when local work asks for it, and
/// nobody otherwise, which leaves Tune off.
fn tune_advisor(
    api_key: Option<&String>,
    scripted: Option<ScriptedState>,
) -> Option<Arc<dyn DeckAdvisor>> {
    match (api_key, scripted) {
        (Some(api_key), _) => Some(Arc::new(Anthropic::new(api_key.to_owned()))),
        (None, Some(state)) => {
            tracing::warn!(?state, "TUNE_ADVISOR=scripted: Tune answers from a script");
            Some(Arc::new(DevAdvisor::new(state)))
        }
        (None, None) => {
            tracing::info!("ANTHROPIC_API_KEY is unset: Tune is off");
            None
        }
    }
}
