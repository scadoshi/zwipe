//! What a Tune run is made of: its key, its limits, its stored answer and how it can end.

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zwipe_core::http::contracts::tune::TuneChart;

use crate::domain::deck::models::deck::get_deck::GetDeckError;
use crate::domain::tune::ports::AdvisorError;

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
    /// Fresh runs one account gets per UTC day, across every feature.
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
}

/// A finished run whose answer can be served again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedRun {
    /// The run's id.
    pub id: Uuid,
    /// Its checked answer.
    pub answer: CheckedAnswer,
}

/// How Tune stands for one account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TuneStatus {
    /// Whether this server runs Tune at all.
    pub enabled: bool,
    /// Fresh runs the account has left today.
    pub runs_left: u32,
    /// Whether the month's spend has reached its cap.
    pub paused: bool,
}

/// How a request for cuts ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CutsOutcome {
    /// The deck's cuts.
    Cuts {
        /// The run the cuts come from.
        run_id: Uuid,
        /// The cuts, weakest card first. Empty when nothing is worth cutting.
        cuts: Vec<CheckedCut>,
        /// Fresh runs the account has left today.
        runs_left: u32,
        /// Whether this request ran the model, or was served a saved answer.
        fresh: bool,
    },
    /// The account has used today's runs.
    NoRunsLeft,
    /// The month's spend has reached its cap.
    Paused,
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
    /// The run isn't the caller's, isn't finished, or doesn't hold the card.
    #[error("no such cut")]
    UnknownCut,
}
