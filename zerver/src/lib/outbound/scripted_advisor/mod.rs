//! A [`DeckAdvisor`] that answers from a script and calls no model, for tests.

pub mod dev;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::Value;
use tokio::sync::Semaphore;

use crate::domain::tune::models::TokenUsage;
use crate::domain::tune::ports::{
    Advice, AdviseFuture, AdvisorError, AdvisorRequest, CallEvent, CallEvents, DeckAdvisor,
    NoAnswer,
};

/// What a scripted call answers with.
#[derive(Debug, Clone, PartialEq)]
pub enum Scripted {
    /// This answer, as a model would give it, streamed as [`pieces`] cuts it.
    Answer(Value),
    /// A run the model was billed for and gave nothing to use.
    NoAnswer(NoAnswer),
    /// An answer whose stream breaks after this much of its text, given in the pieces it
    /// arrives in.
    Broken(Vec<String>),
}

/// An advisor that answers each call with the next scripted reply and keeps every request it
/// was sent. With the script used up, a call fails as an unreachable service would.
///
/// One made with [`ScriptedAdvisor::held`] does nothing until a test lets it: taking a call's
/// request, each piece of its answer, and its end each wait for one step from
/// [`ScriptedAdvisor::let_through`].
#[derive(Debug, Clone, Default)]
pub struct ScriptedAdvisor {
    script: Arc<Mutex<VecDeque<Scripted>>>,
    requests: Arc<Mutex<Vec<AdvisorRequest>>>,
    steps: Option<Arc<Semaphore>>,
}

impl ScriptedAdvisor {
    /// The model name every answer carries.
    pub const MODEL: &'static str = "scripted";

    /// The tokens every call reports: a typical Cuts run.
    pub const USAGE: TokenUsage = TokenUsage {
        tokens_in: 12_000,
        tokens_out: 1_500,
    };

    /// An advisor with an empty script that answers without waiting.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// An advisor with an empty script that waits before every step.
    #[must_use]
    pub fn held() -> Self {
        Self {
            steps: Some(Arc::new(Semaphore::new(0))),
            ..Self::default()
        }
    }

    /// Lets a held advisor take `steps` more steps. A call's steps are: taking the request,
    /// each piece of the answer, then the end.
    pub fn let_through(&self, steps: usize) {
        if let Some(held) = &self.steps {
            held.add_permits(steps);
        }
    }

    /// Adds `reply` to the end of the script.
    pub fn push(&self, reply: Scripted) {
        self.script
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push_back(reply);
    }

    /// Every request taken so far, oldest first.
    #[must_use]
    pub fn requests(&self) -> Vec<AdvisorRequest> {
        self.requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Waits for the next step, when this advisor is held.
    async fn step(&self) {
        if let Some(held) = &self.steps
            && let Ok(step) = held.acquire().await
        {
            step.forget();
        }
    }

    /// Reports `pieces` of an answer to `events`, one step each.
    async fn stream(&self, pieces: &[String], events: &CallEvents) {
        for piece in pieces {
            self.step().await;
            // A closed channel only means nobody follows the call any more.
            let _unfollowed = events.send(CallEvent::Text(piece.clone()));
        }
    }
}

impl DeckAdvisor for ScriptedAdvisor {
    fn advise(&self, request: AdvisorRequest, events: CallEvents) -> AdviseFuture<'_> {
        Box::pin(async move {
            self.step().await;
            self.requests
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(request);
            let next = self
                .script
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .pop_front();
            // A closed channel only means nobody follows the call any more.
            let _unfollowed = events.send(CallEvent::Sent);
            let no_answer = |reason: NoAnswer| AdvisorError::NoAnswer {
                reason,
                usage: Self::USAGE,
            };
            match next {
                Some(Scripted::Answer(answer)) => {
                    self.stream(&pieces(&answer), &events).await;
                    self.step().await;
                    Ok(Advice {
                        answer,
                        model: Self::MODEL.to_owned(),
                        usage: Self::USAGE,
                    })
                }
                Some(Scripted::NoAnswer(reason)) => {
                    self.step().await;
                    Err(no_answer(reason))
                }
                Some(Scripted::Broken(arrived)) => {
                    self.stream(&arrived, &events).await;
                    self.step().await;
                    Err(no_answer(NoAnswer::StreamBroke(
                        "the script broke it".to_owned(),
                    )))
                }
                None => Err(AdvisorError::Call(anyhow::anyhow!(
                    "the script has no reply left"
                ))),
            }
        })
    }
}

/// The text of `answer` in the pieces a scripted stream sends it in: everything up to its
/// `cuts`, then each cut with the comma before it, then the rest. An answer with no `cuts`
/// array is one piece. The pieces together are `answer` as JSON.
#[must_use]
pub fn pieces(answer: &Value) -> Vec<String> {
    let whole = answer.to_string();
    let Some(cuts) = answer.get("cuts").and_then(Value::as_array) else {
        return vec![whole];
    };
    let list = Value::Array(cuts.clone()).to_string();
    let Some((head, tail)) = whole.split_once(&list) else {
        return vec![whole];
    };
    let mut pieces = vec![format!("{head}[")];
    pieces.extend(cuts.iter().enumerate().map(|(at, cut)| {
        let comma = if at == 0 { "" } else { "," };
        format!("{comma}{cut}")
    }));
    pieces.push(format!("]{tail}"));
    pieces
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn an_answers_pieces_are_its_head_each_cut_and_its_tail() {
        let answer = json!({"plan": "p", "cuts": [{"name": "a"}, {"name": "b"}]});
        let cut = pieces(&answer);
        assert_eq!(cut.len(), 4);
        assert_eq!(cut[1], r#"{"name":"a"}"#);
        assert_eq!(cut[2], r#",{"name":"b"}"#);
        assert_eq!(
            serde_json::from_str::<Value>(&cut.concat()).unwrap(),
            answer
        );
        assert_eq!(pieces(&json!({"cuts": []})).concat(), r#"{"cuts":[]}"#);
        assert_eq!(pieces(&json!("text")), [r#""text""#]);
    }
}
