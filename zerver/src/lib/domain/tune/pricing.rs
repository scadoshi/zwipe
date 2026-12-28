//! What a model call costs, for the monthly cap and the run log.

use crate::domain::tune::models::TokenUsage;

/// A model family's price in US cents per million tokens: reading, then writing.
struct Price {
    /// What the model's id starts with.
    model: &'static str,
    /// Cents per million tokens read.
    cents_in: u64,
    /// Cents per million tokens written.
    cents_out: u64,
}

/// Anthropic's list prices for prompts up to 100,000 tokens, which every deck brief is well
/// under. Cache writes and reads are priced as plain reads.
const PRICES: [Price; 3] = [
    Price {
        model: "claude-haiku-5-5",
        cents_in: 10,
        cents_out: 50,
    },
    Price {
        model: "claude-sonnet-5-6",
        cents_in: 200,
        cents_out: 1000,
    },
    Price {
        model: "claude-opus-5-6",
        cents_in: 400,
        cents_out: 2000,
    },
];

/// The cost of `usage` on `model` in millionths of a US dollar, rounded up. A model this table
/// doesn't know is priced as the dearest one in it, so the monthly cap errs toward pausing
/// early.
#[must_use]
pub fn cost_micro_usd(model: &str, usage: TokenUsage) -> i64 {
    let (cents_in, cents_out) = PRICES
        .iter()
        .find(|price| model.starts_with(price.model))
        .map_or_else(
            || {
                (
                    PRICES.iter().map(|price| price.cents_in).max().unwrap_or(0),
                    PRICES
                        .iter()
                        .map(|price| price.cents_out)
                        .max()
                        .unwrap_or(0),
                )
            },
            |price| (price.cents_in, price.cents_out),
        );
    // A cent per million tokens is a hundredth of a micro-dollar per token.
    let hundredths = u64::from(usage.tokens_in)
        .saturating_mul(cents_in)
        .saturating_add(u64::from(usage.tokens_out).saturating_mul(cents_out));
    i64::try_from(hundredths.div_ceil(100)).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typical_haiku_run_costs_about_a_fifth_of_a_cent() {
        let usage = TokenUsage {
            tokens_in: 12_000,
            tokens_out: 1_500,
        };
        // 12,000 x $0.10 + 1,500 x $0.50 per million = $0.00195.
        assert_eq!(cost_micro_usd("claude-haiku-5-5", usage), 1_950);
        assert_eq!(cost_micro_usd("claude-sonnet-5-6", usage), 39_000);
    }

    #[test]
    fn an_unknown_model_is_priced_as_the_dearest_and_a_fraction_rounds_up() {
        let usage = TokenUsage {
            tokens_in: 1,
            tokens_out: 0,
        };
        assert_eq!(cost_micro_usd("claude-haiku-5-5", usage), 1);
        assert_eq!(
            cost_micro_usd("some-new-model", usage),
            cost_micro_usd("claude-opus-5-6", usage)
        );
        assert_eq!(cost_micro_usd("claude-opus-5-6", usage), 4);
    }
}
