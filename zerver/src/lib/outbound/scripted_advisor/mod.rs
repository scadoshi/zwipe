//! A [`DeckAdvisor`] that answers from a script and calls no model, for tests.

pub mod dev;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::Value;

use crate::domain::tune::models::TokenUsage;
use crate::domain::tune::ports::{
    Advice, AdviseFuture, AdvisorError, AdvisorRequest, DeckAdvisor, NoAnswer,
};

/// What a scripted call answers with.
#[derive(Debug, Clone, PartialEq)]
pub enum Scripted {
    /// This answer, as a model would give it.
    Answer(Value),
    /// A run the model was billed for and gave nothing to use.
    NoAnswer(NoAnswer),
}

/// An advisor that answers each call with the next scripted reply and keeps every request it
/// was sent. With the script used up, a call fails as an unreachable service would.
#[derive(Debug, Clone, Default)]
pub struct ScriptedAdvisor {
    script: Arc<Mutex<VecDeque<Scripted>>>,
    requests: Arc<Mutex<Vec<AdvisorRequest>>>,
}

impl ScriptedAdvisor {
    /// The model name every answer carries.
    pub const MODEL: &'static str = "scripted";

    /// The tokens every call reports: a typical Cuts run.
    pub const USAGE: TokenUsage = TokenUsage {
        tokens_in: 12_000,
        tokens_out: 1_500,
    };

    /// An advisor with an empty script.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `reply` to the end of the script.
    pub fn push(&self, reply: Scripted) {
        self.script
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push_back(reply);
    }

    /// Every request sent so far, oldest first.
    #[must_use]
    pub fn requests(&self) -> Vec<AdvisorRequest> {
        self.requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl DeckAdvisor for ScriptedAdvisor {
    fn advise(&self, request: AdvisorRequest) -> AdviseFuture<'_> {
        Box::pin(async move {
            self.requests
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(request);
            let next = self
                .script
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .pop_front();
            match next {
                Some(Scripted::Answer(answer)) => Ok(Advice {
                    answer,
                    model: Self::MODEL.to_owned(),
                    usage: Self::USAGE,
                }),
                Some(Scripted::NoAnswer(reason)) => Err(AdvisorError::NoAnswer {
                    reason,
                    usage: Self::USAGE,
                }),
                None => Err(AdvisorError::Call(anyhow::anyhow!(
                    "the script has no reply left"
                ))),
            }
        })
    }
}
