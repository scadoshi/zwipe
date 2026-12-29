//! What a Tune run is made of: its key, its limits, its stored answer and how it can end.

use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zwipe_core::http::contracts::tune::TuneChart;

use crate::domain::deck::models::deck::get_deck::GetDeckError;
use crate::domain::tune::ports::{AdvisorError, Checking, Efforts};

/// How long one model call of a run may take. No request waits on a call, so this only bounds
/// the run's own task.
pub const CALL_LIMIT: Duration = Duration::from_secs(120);

/// How long a run may stay pending: every call it makes and the work between them. A pending run
/// older than this was lost with its task, reads as failed, and no longer counts against the
/// account's day.
pub const RUN_LIMIT: Duration = Duration::from_secs(300);

/// The fewest cards a deck holds besides its commanders for Cuts to run on it. With fewer there
/// is too little deck to weigh one card against, so the answer is no cuts and no run is used.
pub const MIN_CARDS_FOR_CUTS: usize = 10;

/// A Tune feature. Every feature draws on the same daily runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    /// The cards the deck would miss least.
    Cuts,
}

impl Feature {
    /// The name a run is stored under.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cuts => "cuts",
        }
    }
}

/// Tokens one model call used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TokenUsage {
    /// Tokens read, cached ones included.
    pub tokens_in: u32,
    /// Tokens written.
    pub tokens_out: u32,
}

impl TokenUsage {
    /// This usage and `other` together.
    #[must_use]
    pub fn plus(self, other: Self) -> Self {
        Self {
            tokens_in: self.tokens_in.saturating_add(other.tokens_in),
            tokens_out: self.tokens_out.saturating_add(other.tokens_out),
        }
    }
}

/// How much Tune may be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Fresh runs one account gets per UTC day, across every feature: the free number, or the
    /// number the account's grant carries.
    pub daily_runs: u32,
    /// What every account's runs together may cost per UTC month, in millionths of a US dollar.
    pub monthly_micro_usd: i64,
}

impl Limits {
    /// Limits of `daily_runs` a day and `monthly_usd` whole US dollars a month.
    #[must_use]
    pub fn new(daily_runs: u32, monthly_usd: u32) -> Self {
        Self {
            daily_runs,
            monthly_micro_usd: i64::from(monthly_usd).saturating_mul(1_000_000),
        }
    }

    /// These limits with `daily_runs` a day, as an account's grant sets it.
    #[must_use]
    pub fn with_daily_runs(self, daily_runs: u32) -> Self {
        Self { daily_runs, ..self }
    }
}

/// Who Tune is open to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Audience {
    /// Accounts with a live Tune grant only.
    #[default]
    Granted,
    /// Every account. One with no grant gets the free daily runs.
    Everyone,
}

impl Audience {
    /// Every audience.
    pub const ALL: [Self; 2] = [Self::Granted, Self::Everyone];

    /// The audience's name in a setting.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Granted => "granted",
            Self::Everyone => "everyone",
        }
    }
}

/// What a Tune service runs under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// The model that proposes cuts, which a stored run is keyed by.
    pub model: String,
    /// Whether a model checks each cut, and which.
    pub checking: Checking,
    /// The free daily runs and the monthly cap. A grant's own daily number replaces the free
    /// one for its account.
    pub limits: Limits,
    /// How hard the model works on a run's calls.
    pub efforts: Efforts,
    /// Who Tune is open to.
    pub audience: Audience,
    /// How long Tune stays down after the model's service refuses a call for the account's own
    /// standing.
    pub down_for: Duration,
}

/// What has been used so far, against [`Limits`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsedSoFar {
    /// The account's runs this UTC day that count: finished ones, and ones still running.
    pub runs_today: u32,
    /// What every account's runs this UTC month cost, in millionths of a US dollar.
    pub month_micro_usd: i64,
}

impl UsedSoFar {
    /// Runs the account has left today under `limits`.
    #[must_use]
    pub fn runs_left(&self, limits: Limits) -> u32 {
        limits.daily_runs.saturating_sub(self.runs_today)
    }

    /// Runs the account has used today under `limits`, never more than it gets a day.
    #[must_use]
    pub fn runs_used(&self, limits: Limits) -> u32 {
        self.runs_today.min(limits.daily_runs)
    }

    /// Whether the month's spend has reached the cap in `limits`.
    #[must_use]
    pub fn paused(&self, limits: Limits) -> bool {
        self.month_micro_usd >= limits.monthly_micro_usd
    }
}

/// What makes one run's answer reusable: the same deck, in the same state, asked the same way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunKey {
    /// The account asking.
    pub user_id: Uuid,
    /// The deck asked about.
    pub deck_id: Uuid,
    /// The feature asked for.
    pub feature: Feature,
    /// The deck's state, from its brief.
    pub fingerprint: String,
    /// The prompt's version.
    pub prompt_version: &'static str,
    /// The model asked.
    pub model: String,
}

/// Whether a new run could start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reservation {
    /// The run is stored as pending and counts against today.
    Reserved,
    /// Nothing was stored: this run is already at work under the same key.
    AlreadyRunning(Uuid),
    /// The account has used today's runs.
    NoRunsLeft,
    /// The month's spend has reached its cap.
    Paused,
}

/// One cut that held up against the deck.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckedCut {
    /// The printing the deck holds, which is how a client knows the card.
    pub scryfall_data_id: Uuid,
    /// The card's name as the deck has it.
    pub name: String,
    /// Why the deck would not miss it.
    pub reason: String,
    /// The charts whose numbers back the reason, strongest first.
    pub charts: Vec<TuneChart>,
}

/// Why a run failed, when a reader is told the reason apart from any other failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    /// The model's service refused the call for the account's own standing.
    ProviderDown,
}

impl Failure {
    /// The name a run stores its failure under.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ProviderDown => "provider_down",
        }
    }
}

/// A model's answer after the checks, as a run stores it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CheckedAnswer {
    /// The deck's plan as the model read it.
    #[serde(default)]
    pub plan: String,
    /// The cuts that held up, weakest card first.
    #[serde(default)]
    pub cuts: Vec<CheckedCut>,
    /// What the checks dropped or flagged, and why.
    #[serde(default)]
    pub notes: Vec<String>,
    /// How the deck was put to the model, for whoever reads the run later: `shortlist` or
    /// `full`. Unset on a run stored before its first pass began.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<String>,
    /// Why the run failed, when it failed for a reason a reader is told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<Failure>,
}

/// Where a run is in its work. The order is the order a run moves through them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// Before the proposal is sent.
    Reading,
    /// The proposal is under way: the model is naming cuts, and each complete one is already
    /// being checked.
    Picking,
    /// The proposal has ended with cuts to check: the checks still out are landing, and a
    /// refill may follow. A run with nothing to check stays picking through its refill.
    Checking,
}

impl Stage {
    /// The name a run stores its stage under.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Reading => "reading",
            Self::Picking => "picking",
            Self::Checking => "checking",
        }
    }

    /// The stage stored as `name`. An unknown name reads as the first stage.
    #[must_use]
    pub fn from_stored(name: &str) -> Self {
        match name {
            "picking" => Self::Picking,
            "checking" => Self::Checking,
            _ => Self::Reading,
        }
    }
}

/// How far a run has come, from what the server has seen of the model's answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    /// Where the run is.
    pub stage: Stage,
    /// Candidate cuts the model has written so far, the refill's that the code kept included.
    pub candidates: u32,
    /// Checks that have landed so far, with a verdict or without.
    pub checked: u32,
    /// Checks started so far, one for each candidate the code's own checks kept.
    pub to_check: u32,
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            stage: Stage::Reading,
            candidates: 0,
            checked: 0,
            to_check: 0,
        }
    }
}

/// How a run stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunState {
    /// Its task is still at work.
    Running,
    /// It finished, and its cuts are all it will show.
    Done,
    /// It failed, or was lost with its task. The cuts it had shown stay.
    Failed,
}

/// A run with the same key as a new request, which is served in place of a new run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyedRun {
    /// A finished run and its checked answer.
    Finished {
        /// The run's id.
        id: Uuid,
        /// Its checked answer.
        answer: CheckedAnswer,
    },
    /// A run still at work.
    Running {
        /// The run's id.
        id: Uuid,
    },
}

/// A run of today on the same deck, whatever the deck held when it started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunToday {
    /// The run's id.
    pub id: Uuid,
    /// The deck's state when the run started, from its brief.
    pub fingerprint: String,
    /// How the run stands: running or done, never failed.
    pub state: RunState,
    /// The cuts it has shown so far.
    pub cuts: Vec<CheckedCut>,
}

/// One run as a reader sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunView {
    /// How the run stands.
    pub state: RunState,
    /// How far it has come.
    pub progress: Progress,
    /// When it started.
    pub started_at: DateTime<Utc>,
    /// The cuts that have passed so far, in the order they passed.
    pub cuts: Vec<CheckedCut>,
    /// Why it failed, when it failed for a reason a reader is told.
    pub failure: Option<Failure>,
}

/// A run with what its account has left, which a reader is shown together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunReport {
    /// The run.
    pub run: RunView,
    /// Fresh runs the account has left today.
    pub runs_left: u32,
}

/// How Tune stands for one account.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is its own fact about the account or the app, and any of them can hold beside the others"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TuneStatus {
    /// Whether this server runs Tune at all.
    pub enabled: bool,
    /// Fresh runs the account has left today.
    pub runs_left: u32,
    /// Whether the month's spend has reached its cap.
    pub paused: bool,
    /// Whether the model's service is refusing Tune's calls right now.
    pub down: bool,
    /// Fresh runs the account has used today, never more than it gets a day.
    pub runs_used: u32,
    /// Whether the account has asked for more runs today.
    pub wanted_more: bool,
}

/// How a request for cuts ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CutsOutcome {
    /// The deck's cuts, from a saved answer. No run was used.
    Cuts {
        /// The run the cuts come from.
        run_id: Uuid,
        /// The cuts, weakest card first. Empty when nothing is worth cutting.
        cuts: Vec<CheckedCut>,
        /// Fresh runs the account has left today.
        runs_left: u32,
    },
    /// The deck holds fewer than [`MIN_CARDS_FOR_CUTS`] cards besides its commanders: nothing to
    /// cut, no run made and no model asked.
    TooSmall {
        /// Fresh runs the account has left today.
        runs_left: u32,
    },
    /// A run is at work on the deck: one this request started, or one already under way.
    Running {
        /// The run to read for progress and cuts.
        run_id: Uuid,
        /// Fresh runs the account has left today, this run taken off.
        runs_left: u32,
    },
    /// The account has used today's runs.
    NoRunsLeft,
    /// The month's spend has reached its cap.
    Paused,
    /// The model's service is refusing Tune's calls right now. No run was made.
    Down,
    /// This server doesn't run Tune.
    Off,
}

/// Why a Tune request failed.
#[derive(Debug, thiserror::Error)]
pub enum TuneError {
    /// The deck is missing, isn't the caller's, or failed to load.
    #[error(transparent)]
    Deck(#[from] GetDeckError),
    /// A query failed.
    #[error(transparent)]
    Database(#[from] anyhow::Error),
    /// The model gave no usable answer.
    #[error(transparent)]
    Advisor(#[from] AdvisorError),
    /// The run isn't the caller's or hasn't shown a cut of the card.
    #[error("no such cut")]
    UnknownCut,
    /// The run doesn't exist or isn't the caller's.
    #[error("no such run")]
    UnknownRun,
    /// Tune isn't open to the account.
    #[error("tune isn't open to the account")]
    Closed,
}
