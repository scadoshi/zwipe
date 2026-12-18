//! Currency selector for the price-range filter.

use serde::{Deserialize, Serialize};

/// Currency a price-range filter compares against. Maps to the JSONB key on
/// `scryfall_data.prices`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PriceCurrency {
    /// US Dollars (`TCGplayer`), the default.
    #[default]
    Usd,
    /// Euros (Cardmarket).
    Eur,
    /// MTGO Event Tickets.
    Tix,
}

impl PriceCurrency {
    /// JSONB key on `scryfall_data.prices` for this currency.
    #[must_use]
    pub fn json_key(&self) -> &'static str {
        match self {
            Self::Usd => "usd",
            Self::Eur => "eur",
            Self::Tix => "tix",
        }
    }

    /// Short label for the currency chips.
    #[must_use]
    pub fn label(&self) -> &'static str {
        match self {
            Self::Usd => "USD",
            Self::Eur => "EUR",
            Self::Tix => "TIX",
        }
    }

    /// Parses a currency from its [`json_key`](Self::json_key) ("usd"/"eur"/"tix").
    #[must_use]
    pub fn from_key(key: &str) -> Option<PriceCurrency> {
        match key {
            "usd" => Some(Self::Usd),
            "eur" => Some(Self::Eur),
            "tix" => Some(Self::Tix),
            _ => None,
        }
    }

    /// All currencies in display order.
    #[must_use]
    pub fn all() -> &'static [PriceCurrency] {
        &[Self::Usd, Self::Eur, Self::Tix]
    }

    /// Formats an amount with this currency's symbol/suffix, 2 decimals and a comma between
    /// thousands: `$1,779.24`.
    #[must_use]
    pub fn format_amount(&self, amount: f64) -> String {
        let shown = grouped(amount);
        match self {
            Self::Usd => format!("${shown}"),
            Self::Eur => format!("€{shown}"),
            Self::Tix => format!("{shown} TIX"),
        }
    }
}

/// `amount` to 2 decimals with a comma between each group of three whole digits. An amount that
/// rounds to nothing, such as the `-1e-15` a sum leaves after its last card is taken off, shows
/// as `0.00`, never `-0.00`.
fn grouped(amount: f64) -> String {
    let fixed = format!("{amount:.2}");
    let fixed = if fixed == "-0.00" {
        "0.00".to_owned()
    } else {
        fixed
    };
    let (whole, cents) = fixed.split_once('.').unwrap_or((fixed.as_str(), "00"));
    let (sign, digits) = whole
        .strip_prefix('-')
        .map_or(("", whole), |digits| ("-", digits));
    let mut reversed = String::with_capacity(digits.len().saturating_mul(2));
    for (at, digit) in digits.chars().rev().enumerate() {
        if at != 0 && at % 3 == 0 {
            reversed.push(',');
        }
        reversed.push(digit);
    }
    let whole: String = reversed.chars().rev().collect();
    format!("{sign}{whole}.{cents}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_group_their_thousands() {
        assert_eq!(PriceCurrency::Usd.format_amount(1779.237), "$1,779.24");
        assert_eq!(PriceCurrency::Eur.format_amount(9.1), "€9.10");
        assert_eq!(
            PriceCurrency::Tix.format_amount(1_234_567.0),
            "1,234,567.00 TIX"
        );
        assert_eq!(PriceCurrency::Usd.format_amount(999.995), "$1,000.00");
    }

    #[test]
    fn an_amount_that_rounds_to_nothing_has_no_sign() {
        for amount in [-0.0, -1.0e-15, -0.004] {
            assert_eq!(PriceCurrency::Usd.format_amount(amount), "$0.00");
            assert_eq!(PriceCurrency::Tix.format_amount(amount), "0.00 TIX");
        }
        assert_eq!(PriceCurrency::Eur.format_amount(-0.01), "€-0.01");
    }
}
