//! What a model call has used so far, readable while the call is still out.

use std::sync::atomic::{AtomicU32, Ordering};

use crate::domain::tune::models::TokenUsage;
use crate::domain::tune::ports::{Advice, AdvisorError, NoAnswer};

/// The running token count of one question to a model, shared by the advisor that reports it and
/// the run that pays for it.
///
/// A call dropped at a time limit hands nothing back, so the run bills it by its meter. A
/// question asked twice keeps one meter for both calls.
#[derive(Debug, Default)]
pub struct Meter {
    /// The most the call under way has reported.
    current: Counts,
    /// What the finished call before it used.
    settled: Counts,
}

/// Tokens in and out, each on its own.
#[derive(Debug, Default)]
struct Counts {
    tokens_in: AtomicU32,
    tokens_out: AtomicU32,
}

impl Counts {
    fn read(&self) -> TokenUsage {
        TokenUsage {
            tokens_in: self.tokens_in.load(Ordering::Relaxed),
            tokens_out: self.tokens_out.load(Ordering::Relaxed),
        }
    }

    fn set(&self, usage: TokenUsage) {
        self.tokens_in.store(usage.tokens_in, Ordering::Relaxed);
        self.tokens_out.store(usage.tokens_out, Ordering::Relaxed);
    }
}

impl Meter {
    /// Takes in what the call under way has used so far. Each count keeps the most it was ever
    /// told, so a lower report changes nothing.
    pub fn report(&self, so_far: TokenUsage) {
        self.current
            .tokens_in
            .fetch_max(so_far.tokens_in, Ordering::Relaxed);
        self.current
            .tokens_out
            .fetch_max(so_far.tokens_out, Ordering::Relaxed);
    }

    /// Ends the call under way as having used `usage`, whatever it reported, so the next call
    /// on the same question counts on top of it.
    pub fn settle(&self, usage: TokenUsage) {
        self.settled.set(self.settled.read().plus(usage));
        self.current.set(TokenUsage::default());
    }

    /// What the question has used so far, as far as anyone has said.
    #[must_use]
    pub fn used(&self) -> TokenUsage {
        self.settled.read().plus(self.current.read())
    }

    /// What to bill a question that ended with `outcome`. A finished call has said exactly what
    /// it used. One that ran out of time or whose stream broke is billed the most that either
    /// its error or the meter says, count by count.
    #[must_use]
    pub fn billed(&self, outcome: &Result<Advice, AdvisorError>) -> TokenUsage {
        match outcome {
            Ok(advice) => advice.usage,
            Err(AdvisorError::NoAnswer { reason, usage }) => match reason {
                NoAnswer::StreamBroke(_) | NoAnswer::TimedOut => {
                    let metered = self.used();
                    TokenUsage {
                        tokens_in: usage.tokens_in.max(metered.tokens_in),
                        tokens_out: usage.tokens_out.max(metered.tokens_out),
                    }
                }
                NoAnswer::Refused
                | NoAnswer::CutOff
                | NoAnswer::SchemaMismatch
                | NoAnswer::NotJson
                | NoAnswer::Stopped(_) => *usage,
            },
            Err(AdvisorError::Call(_)) => self.used(),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn usage(tokens_in: u32, tokens_out: u32) -> TokenUsage {
        TokenUsage {
            tokens_in,
            tokens_out,
        }
    }

    fn no_answer(reason: NoAnswer, usage: TokenUsage) -> Result<Advice, AdvisorError> {
        Err(AdvisorError::NoAnswer { reason, usage })
    }

    #[test]
    fn a_meter_keeps_the_most_it_was_told_and_adds_a_second_call_on_top() {
        let meter = Meter::default();
        assert_eq!(meter.used(), usage(0, 0));
        meter.report(usage(12_000, 40));
        meter.report(usage(0, 90));
        meter.report(usage(12_000, 60));
        assert_eq!(meter.used(), usage(12_000, 90));

        meter.settle(usage(12_000, 70));
        assert_eq!(
            meter.used(),
            usage(12_000, 70),
            "the exact count replaces it"
        );
        meter.report(usage(12_000, 5));
        assert_eq!(meter.used(), usage(24_000, 75));
    }

    #[test]
    fn only_a_dropped_or_broken_call_is_billed_by_its_meter() {
        let meter = Meter::default();
        meter.report(usage(12_000, 900));
        let said = usage(12_500, 600);
        let finished = Ok(Advice {
            answer: json!({}),
            model: "m".to_owned(),
            usage: said,
        });
        assert_eq!(meter.billed(&finished), said);
        for reason in [
            NoAnswer::Refused,
            NoAnswer::CutOff,
            NoAnswer::SchemaMismatch,
            NoAnswer::NotJson,
            NoAnswer::Stopped("tool_use".to_owned()),
        ] {
            assert_eq!(
                meter.billed(&no_answer(reason.clone(), said)),
                said,
                "{reason}"
            );
        }
        for reason in [
            NoAnswer::TimedOut,
            NoAnswer::StreamBroke("reset".to_owned()),
        ] {
            assert_eq!(
                meter.billed(&no_answer(reason.clone(), said)),
                usage(12_500, 900),
                "{reason}: the most of each count"
            );
        }
    }
}
