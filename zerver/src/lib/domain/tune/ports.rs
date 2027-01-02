//! Tune's ports: the model that advises on a deck, and where runs are kept.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use serde_json::Value;
use tokio::sync::mpsc::UnboundedSender;
use uuid::Uuid;
use zwipe_core::http::contracts::tune::TuneAction;

use crate::domain::email::ports::EmailSender;
use crate::domain::tune::adds::candidates::PoolCard;
use crate::domain::tune::meter::Meter;
use crate::domain::tune::models::{
    CheckedAnswer, Failure, KeyedRun, Limits, Progress, RatedCut, Rating, Reservation, RunKey,
    RunToday, RunView, TokenUsage, UsedSoFar,
};
use crate::domain::tune::pace::DayReport;

/// One question for a model.
#[derive(Debug, Clone, PartialEq)]
pub struct AdvisorRequest {
    /// The model to ask, as the service names it.
    pub model: String,
    /// The system prompt.
    pub system: String,
    /// The user prompt: the deck's brief and the question.
    pub user: String,
    /// The JSON schema the answer has to match.
    pub schema: Value,
    /// How hard the model works on it.
    pub effort: Effort,
    /// Whether the model thinks before it answers.
    pub thinking: Thinking,
    /// Most tokens the answer may take, thinking included.
    pub max_tokens: u32,
}

/// How hard a model works on one question, as the Messages API's `output_config.effort` names
/// it. Lower is faster and cheaper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effort {
    /// The least thinking.
    Low,
    /// The API's middle setting.
    Medium,
    /// More thinking.
    High,
}

impl Effort {
    /// Every effort, lowest first.
    pub const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];

    /// The effort's name in a request and in a setting.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

/// Whether a model thinks before it answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Thinking {
    /// As the model does when a request says nothing of it.
    #[default]
    Unset,
    /// Not at all, on a model that can go without. A model that always thinks is asked as with
    /// [`Thinking::Unset`].
    Off,
}

/// Whether a model checks each cut of a Cuts run before a player sees it, and which model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checking {
    /// Whether each cut gets a check of its own. Without, a cut the code's checks keep is
    /// shown as it is.
    pub each_cut: bool,
    /// The model that checks, which is also the one a run falls back to for its whole work
    /// when the proposing model refuses.
    pub model: String,
}

/// The efforts of a Cuts run's two kinds of call. The refill of a proposal that read the whole
/// deck is always at [`Effort::Medium`], and of one that read a shortlist at [`Effort::Low`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Efforts {
    /// The first proposal's.
    pub propose: Effort,
    /// Each check's.
    pub verify: Effort,
}

impl Default for Efforts {
    fn default() -> Self {
        Self {
            propose: Effort::Low,
            verify: Effort::Medium,
        }
    }
}

/// The model's answer to one question.
#[derive(Debug, Clone, PartialEq)]
pub struct Advice {
    /// The answer, parsed, in the shape of the request's schema.
    pub answer: Value,
    /// The model that answered, as the service names it.
    pub model: String,
    /// The tokens the call used.
    pub usage: TokenUsage,
}

/// Why a call that reached the model gave no answer to use.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NoAnswer {
    /// The model declined the request.
    #[error("the model refused")]
    Refused,
    /// The answer ran into the output limit.
    #[error("the answer was cut off at the output limit")]
    CutOff,
    /// The answer doesn't match the schema.
    #[error("the answer doesn't match the schema")]
    SchemaMismatch,
    /// The answer holds no JSON text.
    #[error("the answer isn't JSON")]
    NotJson,
    /// The model stopped for another reason.
    #[error("the model stopped early: {0}")]
    Stopped(String),
    /// The answer's stream ended before the message did, or carried an error.
    #[error("the answer's stream broke: {0}")]
    StreamBroke(String),
    /// The call ran past the time one call may take.
    #[error("the call ran out of time")]
    TimedOut,
}

/// A failed run.
#[derive(Debug, thiserror::Error)]
pub enum AdvisorError {
    /// The model was reached and billed, and gave nothing to use.
    #[error("{reason}")]
    NoAnswer {
        /// What went wrong.
        reason: NoAnswer,
        /// The tokens the call used all the same.
        usage: TokenUsage,
    },
    /// The call itself failed: the service was unreachable, timed out or answered an error.
    #[error("the advisor call failed: {0:#}")]
    Call(#[source] anyhow::Error),
}

/// Marks an [`AdvisorError::Call`] the model's service refused for the account's own standing:
/// no credit, a billing problem, a bad key or no permission. The same call would be refused
/// again, whoever asks, until the operator puts the account right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the provider refused the account")]
pub struct ProviderRefused;

impl AdvisorError {
    /// A failed call the service refused for the account's own standing, said as `said`.
    #[must_use]
    pub fn provider_refused(said: String) -> Self {
        Self::Call(anyhow::Error::new(ProviderRefused).context(said))
    }

    /// Whether the service refused the call for the account's own standing.
    #[must_use]
    pub fn is_provider_refusal(&self) -> bool {
        match self {
            Self::Call(error) => error.downcast_ref::<ProviderRefused>().is_some(),
            Self::NoAnswer { .. } => false,
        }
    }
}

/// Who Tune mails about its own state, and how.
#[derive(Debug, Clone)]
pub struct Operator {
    /// Sends the email.
    pub sender: Arc<dyn EmailSender>,
    /// The operator's address.
    pub address: String,
}

/// What an advisor reports while a call is under way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallEvent {
    /// The question is on its way to the model.
    Sent,
    /// The next piece of the answer's text, in order. The pieces together are the whole answer.
    Text(String),
}

/// Where an advisor reports a call's [`CallEvent`]s. A closed channel is not an error: the
/// advisor goes on and returns its answer.
pub type CallEvents = UnboundedSender<CallEvent>;

/// Future returned by [`DeckAdvisor::advise`], boxed so the port is object safe.
pub type AdviseFuture<'a> = Pin<Box<dyn Future<Output = Result<Advice, AdvisorError>> + Send + 'a>>;

/// Outbound port for the models that advise on a deck.
///
/// The Tune service holds it as `Arc<dyn DeckAdvisor>`: the Anthropic adapter in
/// `outbound/anthropic` asks the model each request names, and the integration tests swap in one that answers
/// from a script. Each call is billed, so the service makes one only after a run is reserved.
/// A Cuts run makes one to propose cuts and one to check each cut's reason, the checks running
/// side by side, and when few cuts pass one more proposal with its own checks.
pub trait DeckAdvisor: std::fmt::Debug + Send + Sync + 'static {
    /// Asks the model one question and returns its parsed answer. The answer is read as a
    /// stream: `events` gets [`CallEvent::Sent`] once, then the answer's text as it arrives, and
    /// `meter` is told what the call has used as soon as anything is known of it, since the
    /// caller may drop the call before it answers.
    fn advise_metered(
        &self,
        request: AdvisorRequest,
        events: CallEvents,
        meter: Arc<Meter>,
    ) -> AdviseFuture<'_>;

    /// [`DeckAdvisor::advise_metered`] for a caller that never drops the call.
    fn advise(&self, request: AdvisorRequest, events: CallEvents) -> AdviseFuture<'_> {
        self.advise_metered(request, events, Arc::new(Meter::default()))
    }
}

/// Where Tune's runs and what players did with them are kept.
pub trait TuneRepository: Clone + Send + Sync + 'static {
    /// What `user_id` has run on the UTC day of `now`, and what every account's runs cost that
    /// day and that month. A run still pending counts toward the day until it is older than
    /// [`RUN_LIMIT`](crate::domain::tune::models::RUN_LIMIT), then no longer.
    fn fetch_used_at(
        &self,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<UsedSoFar, anyhow::Error>> + Send;

    /// Whether `user_id` has verified its email. `false` when there is no such account.
    fn fetch_email_verified(
        &self,
        user_id: Uuid,
    ) -> impl Future<Output = Result<bool, anyhow::Error>> + Send;

    /// [`TuneRepository::fetch_used_at`] by the system's clock.
    fn fetch_used(
        &self,
        user_id: Uuid,
    ) -> impl Future<Output = Result<UsedSoFar, anyhow::Error>> + Send {
        self.fetch_used_at(user_id, Utc::now())
    }

    /// What the runs of the UTC day of `now` came to, across every account.
    fn fetch_day_report(
        &self,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<DayReport, anyhow::Error>> + Send;

    /// The newest run with `key` that can be served again: a finished one, or one still running
    /// and no older than [`RUN_LIMIT`](crate::domain::tune::models::RUN_LIMIT).
    fn fetch_keyed_run(
        &self,
        key: &RunKey,
    ) -> impl Future<Output = Result<Option<KeyedRun>, anyhow::Error>> + Send;

    /// The runs of this UTC day with `key` in everything but its fingerprint that have stored an
    /// answer, newest first: finished ones, and ones still running and no older than
    /// [`RUN_LIMIT`](crate::domain::tune::models::RUN_LIMIT). The newest few only.
    fn fetch_runs_today(
        &self,
        key: &RunKey,
    ) -> impl Future<Output = Result<Vec<RunToday>, anyhow::Error>> + Send;

    /// Run `run_id` as it stands, when it is `user_id`'s. A pending run older than
    /// [`RUN_LIMIT`](crate::domain::tune::models::RUN_LIMIT) reads as failed.
    fn fetch_run(
        &self,
        user_id: Uuid,
        run_id: Uuid,
    ) -> impl Future<Output = Result<Option<RunView>, anyhow::Error>> + Send;

    /// Stores run `run_id` with `key` as pending, unless a run with `key` is already at work,
    /// the month's cap is reached, or the account has no runs left under `limits`. Every account's
    /// reservations are taken one at a time, so requests at once can't both take the last run,
    /// start two runs on one deck or spend the same dollar. The account's runs left are the ones
    /// [`TuneRepository::fetch_used_at`] reads at `now`.
    fn reserve_run_at(
        &self,
        run_id: Uuid,
        key: &RunKey,
        limits: Limits,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<Reservation, anyhow::Error>> + Send;

    /// [`TuneRepository::reserve_run_at`] by the system's clock.
    fn reserve_run(
        &self,
        run_id: Uuid,
        key: &RunKey,
        limits: Limits,
    ) -> impl Future<Output = Result<Reservation, anyhow::Error>> + Send {
        self.reserve_run_at(run_id, key, limits, Utc::now())
    }

    /// Stores how far pending run `run_id` has come, and with `answer` the cuts that have passed
    /// so far. A count never goes down and a stage never goes back, whatever `progress` holds.
    fn save_progress(
        &self,
        run_id: Uuid,
        progress: Progress,
        answer: Option<&CheckedAnswer>,
    ) -> impl Future<Output = Result<(), anyhow::Error>> + Send;

    /// Finishes run `run_id` with its checked answer, token usage and cost in millionths of a US
    /// dollar.
    fn complete_run(
        &self,
        run_id: Uuid,
        usage: TokenUsage,
        cost_micro_usd: i64,
        answer: &CheckedAnswer,
    ) -> impl Future<Output = Result<(), anyhow::Error>> + Send;

    /// Marks run `run_id` failed, with what it used and cost all the same, and with `failure`
    /// when a reader is told why. The cuts it has stored stay. A failed run doesn't count
    /// against the account's day; its cost counts toward the month.
    fn fail_run(
        &self,
        run_id: Uuid,
        usage: TokenUsage,
        cost_micro_usd: i64,
        failure: Option<Failure>,
    ) -> impl Future<Output = Result<(), anyhow::Error>> + Send;

    /// Marks every run still pending failed and says how many there were. A run is worked on by
    /// the process that started it, so this is for a server that has just started: none of its
    /// own are at work yet. What the runs stored so far stays, and none counts against its
    /// account's day. What each cost is not known, so the app's spend keeps what it was held at.
    fn fail_pending_runs(&self) -> impl Future<Output = Result<u64, anyhow::Error>> + Send;

    /// Records that `user_id` asked for more runs, once a UTC day. `false`, and nothing
    /// recorded, when the account has already asked today.
    fn record_want_more(
        &self,
        user_id: Uuid,
    ) -> impl Future<Output = Result<bool, anyhow::Error>> + Send;

    /// Whether `user_id` has asked for more runs this UTC day.
    fn fetch_wanted_more(
        &self,
        user_id: Uuid,
    ) -> impl Future<Output = Result<bool, anyhow::Error>> + Send;

    /// Records what the player did with the cut or add of card `scryfall_data_id` in run
    /// `run_id`. `false`, and nothing recorded, when the run isn't `user_id`'s or has shown
    /// neither a cut nor an add of that card. The run may still be running, or have failed
    /// after showing the card.
    fn record_event(
        &self,
        user_id: Uuid,
        run_id: Uuid,
        scryfall_data_id: Uuid,
        action: TuneAction,
    ) -> impl Future<Output = Result<bool, anyhow::Error>> + Send;

    /// Stores what the player thought of the cut or add `rating` names in run `run_id`, in
    /// place of any rating of that card already there. `false`, and nothing stored, when the
    /// run isn't `user_id`'s, has shown neither a cut nor an add of that card, or the reason
    /// is the other list's: an add's "bad in this deck" on a cut, a cut's "good in this deck"
    /// on an add.
    fn record_rating(
        &self,
        user_id: Uuid,
        run_id: Uuid,
        rating: &Rating,
    ) -> impl Future<Output = Result<bool, anyhow::Error>> + Send;

    /// The cards of run `run_id`'s cuts that have a rating, each with its verdict.
    fn fetch_rated(
        &self,
        run_id: Uuid,
    ) -> impl Future<Output = Result<Vec<RatedCut>, anyhow::Error>> + Send;

    /// The cards Adds builds a candidate list from, for a deck whose colors are `identity`:
    /// one printing of each card a Commander deck may play that has an EDHREC rank and is
    /// inside those colors, best rank first. Of those it holds the
    /// [`FILLER_DEPTH`](crate::domain::tune::adds::candidates::FILLER_DEPTH) best-ranked of any color, the
    /// [`RANKED_DEPTH`](crate::domain::tune::adds::candidates::RANKED_DEPTH) best-ranked inside `identity`, and every one
    /// whose lowercased name or front face is among `names`.
    fn fetch_add_pool(
        &self,
        identity: &[String],
        names: &[String],
    ) -> impl Future<Output = Result<Vec<PoolCard>, anyhow::Error>> + Send;

    /// Reads the cards [`fetch_add_pool`](Self::fetch_add_pool) narrows, unless they are held
    /// already, so the next pool is served without reading them.
    fn warm_add_pool(&self) -> impl Future<Output = Result<(), anyhow::Error>> + Send;

    /// The lowercased names of the cards `user_id`'s deck `deck_id` was shown as adds in the
    /// last [`SHOWN_REST_DAYS`](crate::domain::tune::adds::candidates::SHOWN_REST_DAYS) days:
    /// every add of a finished run of adds on the deck that started in that time, whatever
    /// the deck held then.
    fn fetch_shown_adds(
        &self,
        user_id: Uuid,
        deck_id: Uuid,
    ) -> impl Future<Output = Result<Vec<String>, anyhow::Error>> + Send;

    /// The lowercased names of the cards the player removed from deck `deck_id` and that the
    /// deck's card search still holds out for it: the two share one number of days. A card
    /// only skipped in the search is not among them.
    fn fetch_removed_cards(
        &self,
        deck_id: Uuid,
    ) -> impl Future<Output = Result<Vec<String>, anyhow::Error>> + Send;
}
