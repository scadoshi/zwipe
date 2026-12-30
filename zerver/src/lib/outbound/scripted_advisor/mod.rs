//! A [`DeckAdvisor`] that answers from a script and calls no model, for tests.

pub mod dev;

use std::collections::{HashMap, VecDeque};
use std::future;
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::Value;
use tokio::sync::Semaphore;

use crate::domain::tune::meter::Meter;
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
    /// A call that reports this much used, streams these pieces of its answer, and then never
    /// ends.
    Hangs(TokenUsage, Vec<String>),
    /// A call the service turns away for the account's own standing, as with no credit left:
    /// nothing is billed.
    Refused,
}

/// What a scripted refusal says, as the Messages API words a call on an account out of credit.
pub const REFUSAL: &str = "the Messages API answered 400 Bad Request: Your credit balance is too low to access the Anthropic API.";

/// What opens the cut in a check's prompt. A prompt without it is a proposal's.
pub const CUT_TO_CHECK: &str = "<cut_to_check>\n";

/// What marks a refill's prompt among the proposals.
pub const REFILL: &str = "have already been looked at and are settled";

/// The name of the card a check's `prompt` asks about, or `None` for a proposal's prompt.
#[must_use]
pub fn checked_card(prompt: &str) -> Option<&str> {
    let (_, cut) = prompt.split_once(CUT_TO_CHECK)?;
    dev::listed_card(cut.lines().next()?).map(|card| card.name)
}

/// A check's answer with `verdict`, as a model would give it.
#[must_use]
pub fn verdict(verdict: &str) -> Value {
    serde_json::json!({"fact_lines": "none", "checked": "scripted", "verdict": verdict})
}

/// An advisor that answers from a script and keeps every request it was sent.
///
/// A first proposal is answered with the next reply of the script, in order; with the script
/// used up, it fails as an unreachable service would. A check is answered by its card: with the
/// reply scripted for that card's name, and with a failing verdict when there is none. Checks
/// run side by side, so their order is never scripted. A refill is answered with the next
/// reply scripted for refills, and finds no more cuts when there is none.
///
/// One made with [`ScriptedAdvisor::held`] does nothing until a test lets it. A proposal's
/// steps are taking its request, each piece of its answer, and its end, each let through by
/// [`ScriptedAdvisor::let_through`]. A check takes its request at once and then waits for one
/// of [`ScriptedAdvisor::let_checks_through`] before it answers. A refill is never held.
#[derive(Debug, Clone, Default)]
pub struct ScriptedAdvisor {
    script: Arc<Mutex<VecDeque<Scripted>>>,
    verdicts: Arc<Mutex<HashMap<String, Scripted>>>,
    refills: Arc<Mutex<VecDeque<Scripted>>>,
    requests: Arc<Mutex<Vec<AdvisorRequest>>>,
    steps: Option<Arc<Semaphore>>,
    checks: Option<Arc<Semaphore>>,
}

impl ScriptedAdvisor {
    /// The model name every answer carries.
    pub const MODEL: &'static str = "scripted";

    /// The tokens every call reports: a typical proposal.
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
            checks: Some(Arc::new(Semaphore::new(0))),
            ..Self::default()
        }
    }

    /// Lets a held advisor take `steps` more steps of its proposals.
    pub fn let_through(&self, steps: usize) {
        if let Some(held) = &self.steps {
            held.add_permits(steps);
        }
    }

    /// Lets `checks` more of a held advisor's checks answer.
    pub fn let_checks_through(&self, checks: usize) {
        if let Some(held) = &self.checks {
            held.add_permits(checks);
        }
    }

    /// Adds `reply` to the end of the script of proposals.
    pub fn push(&self, reply: Scripted) {
        self.script
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push_back(reply);
    }

    /// Scripts the check of the card named `name`, in any case, to answer `reply`.
    pub fn check(&self, name: &str, reply: Scripted) {
        self.verdicts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(name.to_lowercase(), reply);
    }

    /// Adds `reply` to the end of the script of refills.
    pub fn push_refill(&self, reply: Scripted) {
        self.refills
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

    /// Waits for the next step of `held`, when this advisor is held.
    async fn step(held: Option<&Arc<Semaphore>>) {
        if let Some(held) = held
            && let Ok(step) = held.acquire().await
        {
            step.forget();
        }
    }

    /// Reports `pieces` of an answer to `events`, one step each.
    async fn stream(&self, pieces: &[String], events: &CallEvents) {
        for piece in pieces {
            Self::step(self.steps.as_ref()).await;
            // A closed channel only means nobody follows the call any more.
            let _unfollowed = events.send(CallEvent::Text(piece.clone()));
        }
    }

    /// Keeps `request` and picks the reply to it: a check's by its card, a refill's the next
    /// scripted for refills, a first proposal's the next in the script.
    fn take(&self, request: AdvisorRequest) -> Option<Scripted> {
        let card = checked_card(&request.user).map(str::to_lowercase);
        let is_refill = request.user.contains(REFILL);
        self.requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(request);
        match card {
            Some(card) => Some(
                self.verdicts
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .get(&card)
                    .cloned()
                    .unwrap_or_else(|| Scripted::Answer(verdict("fail"))),
            ),
            None if is_refill => Some(
                self.refills
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .pop_front()
                    .unwrap_or_else(|| {
                        Scripted::Answer(serde_json::json!({"plan": "", "cuts": []}))
                    }),
            ),
            None => self
                .script
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .pop_front(),
        }
    }
}

impl DeckAdvisor for ScriptedAdvisor {
    /// A call that ends reports more to `meter` than it says it used at its end, so a test's
    /// costs show which of the two was billed.
    fn advise_metered(
        &self,
        request: AdvisorRequest,
        events: CallEvents,
        meter: Arc<Meter>,
    ) -> AdviseFuture<'_> {
        Box::pin(async move {
            let is_check = checked_card(&request.user).is_some();
            let unheld = is_check || request.user.contains(REFILL);
            let held = if unheld { None } else { self.steps.as_ref() };
            Self::step(held).await;
            let next = self.take(request);
            // A closed channel only means nobody follows the call any more.
            let _unfollowed = events.send(CallEvent::Sent);
            if is_check {
                Self::step(self.checks.as_ref()).await;
            }
            let no_answer = |reason: NoAnswer| AdvisorError::NoAnswer {
                reason,
                usage: Self::USAGE,
            };
            match next {
                Some(Scripted::Answer(answer)) => {
                    meter.report(Self::USAGE.plus(Self::USAGE));
                    if !unheld {
                        self.stream(&pieces(&answer), &events).await;
                    }
                    Self::step(held).await;
                    Ok(Advice {
                        answer,
                        model: Self::MODEL.to_owned(),
                        usage: Self::USAGE,
                    })
                }
                Some(Scripted::NoAnswer(reason)) => {
                    Self::step(held).await;
                    Err(no_answer(reason))
                }
                Some(Scripted::Broken(arrived)) => {
                    self.stream(&arrived, &events).await;
                    Self::step(held).await;
                    Err(no_answer(NoAnswer::StreamBroke(
                        "the script broke it".to_owned(),
                    )))
                }
                Some(Scripted::Hangs(used, arrived)) => {
                    meter.report(used);
                    self.stream(&arrived, &events).await;
                    future::pending().await
                }
                Some(Scripted::Refused) => {
                    Self::step(held).await;
                    Err(AdvisorError::provider_refused(REFUSAL.to_owned()))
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

    #[test]
    fn a_checks_prompt_names_its_card_and_a_proposals_names_none() {
        let check = "<other_cards>\nA | {1} | Artifact\n</other_cards>\n\n<cut_to_check>\n#12 Sol Ring x2 | {1} | Artifact | roles: ramp\n{T}: Add {C}{C}.\nreason: Too good.\n</cut_to_check>\n\nCheck this cut.";
        assert_eq!(checked_card(check), Some("Sol Ring"));
        assert_eq!(
            checked_card("<cards>\n#12 Sol Ring | {1} | Artifact\n</cards>"),
            None
        );
    }
}
