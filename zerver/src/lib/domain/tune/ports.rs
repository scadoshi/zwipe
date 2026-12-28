//! Tune's ports: the model that advises on a deck, and where runs are kept.

use std::future::Future;
use std::pin::Pin;

use serde_json::Value;
use uuid::Uuid;
use zwipe_core::http::contracts::tune::TuneAction;

use crate::domain::tune::models::{
    CheckedAnswer, Limits, Reservation, RunKey, SavedRun, TokenUsage, UsedSoFar,
};

/// One question for the model.
#[derive(Debug, Clone, PartialEq)]
pub struct AdvisorRequest {
    /// The system prompt.
    pub system: String,
    /// The user prompt: the deck's brief and the question.
    pub user: String,
    /// The JSON schema the answer has to match.
    pub schema: Value,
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
    /// The second pass's verdicts can't be read, so no cut was checked.
    #[error("the verdicts on the cuts can't be read")]
    UnreadableVerdicts,
    /// The model stopped for another reason.
    #[error("the model stopped early: {0}")]
    Stopped(String),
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

/// Future returned by [`DeckAdvisor::advise`], boxed so the port is object safe.
pub type AdviseFuture<'a> = Pin<Box<dyn Future<Output = Result<Advice, AdvisorError>> + Send + 'a>>;

/// Outbound port for the model that advises on a deck.
///
/// The Tune service holds it as `Arc<dyn DeckAdvisor>`: the Anthropic adapter in
/// `outbound/anthropic` asks a real model, and the integration tests swap in one that answers
/// from a script. Each call is billed, so the service makes one only after a run is reserved.
/// A Cuts run makes two: one to propose cuts, one to check their reasons.
pub trait DeckAdvisor: std::fmt::Debug + Send + Sync + 'static {
    /// Asks the model one question and returns its parsed answer.
    fn advise(&self, request: AdvisorRequest) -> AdviseFuture<'_>;
}

/// Where Tune's runs and what players did with them are kept.
pub trait TuneRepository: Clone + Send + Sync + 'static {
    /// What `user_id` has run today and what every account's runs cost this month, both by UTC.
    /// A run still pending counts toward today for two minutes, then no longer.
    fn fetch_used(
        &self,
        user_id: Uuid,
    ) -> impl Future<Output = Result<UsedSoFar, anyhow::Error>> + Send;

    /// The newest finished run with `key`, whose answer can be served again.
    fn fetch_saved_run(
        &self,
        key: &RunKey,
    ) -> impl Future<Output = Result<Option<SavedRun>, anyhow::Error>> + Send;

    /// Stores run `run_id` with `key` as pending, unless the month's cap is reached or the
    /// account has no runs left under `limits`. An account's reservations are taken one at a
    /// time, so two requests at once can't both take the last run.
    fn reserve_run(
        &self,
        run_id: Uuid,
        key: &RunKey,
        limits: Limits,
    ) -> impl Future<Output = Result<Reservation, anyhow::Error>> + Send;

    /// Finishes run `run_id` with its checked answer, token usage and cost in millionths of a US
    /// dollar.
    fn complete_run(
        &self,
        run_id: Uuid,
        usage: TokenUsage,
        cost_micro_usd: i64,
        answer: &CheckedAnswer,
    ) -> impl Future<Output = Result<(), anyhow::Error>> + Send;

    /// Marks run `run_id` failed, with what it used and cost all the same. A failed run doesn't
    /// count against the account's day; its cost counts toward the month.
    fn fail_run(
        &self,
        run_id: Uuid,
        usage: TokenUsage,
        cost_micro_usd: i64,
    ) -> impl Future<Output = Result<(), anyhow::Error>> + Send;

    /// Records what the player did with the cut of card `scryfall_data_id` in run `run_id`.
    /// `false`, and nothing recorded, when the run isn't `user_id`'s, isn't finished, or doesn't
    /// cut that card.
    fn record_event(
        &self,
        user_id: Uuid,
        run_id: Uuid,
        scryfall_data_id: Uuid,
        action: TuneAction,
    ) -> impl Future<Output = Result<bool, anyhow::Error>> + Send;
}
