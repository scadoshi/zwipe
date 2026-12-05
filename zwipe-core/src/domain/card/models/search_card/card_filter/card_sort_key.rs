//! Sort key options (name, CMC, rarity, etc.).

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use crate::domain::card::scryfall_data::ScryfallData;
use crate::domain::card::search_card::card_filter::sort_direction::SortDirection;

/// The field a card search orders by.
#[expect(missing_docs, reason = "each variant names the field it sorts by")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CardSortKey {
    Name,
    Cmc,
    Power,
    Toughness,
    Rarity,
    ReleasedAt,
    PriceUsd,
    PriceEur,
    PriceTix,
    EdhrecRank,
    Random,
    /// The closest names to the name query first (the whole name, then a first word that is
    /// the query, then a name that starts with it, then a word that does), each tier by EDHREC
    /// rank, unranked last, then by name. Quick add's order; a sort picker doesn't offer it,
    /// so [`CardSortKey::all`] leaves it out.
    BestMatch,
    /// The collector number, its leading digits compared as a number (99 before 100), then the
    /// whole number as text. With a set filter it orders by the card's printing in those sets,
    /// which is the printing the search shows; a set's page uses it, so a sort picker doesn't
    /// offer it and [`CardSortKey::all`] leaves it out.
    CollectorNumber,
}

#[expect(missing_docs, reason = "the method names say what each returns")]
impl CardSortKey {
    #[must_use]
    pub fn all() -> Vec<Self> {
        vec![
            Self::Name,
            Self::Cmc,
            Self::Power,
            Self::Toughness,
            Self::Rarity,
            Self::ReleasedAt,
            Self::PriceUsd,
            Self::PriceEur,
            Self::PriceTix,
            Self::EdhrecRank,
            Self::Random,
        ]
    }
}

impl CardSortKey {
    /// Ascending comparison of two cards under this key. Missing/non-numeric
    /// values sort last (ascending); `Random` compares equal; shuffling is the
    /// collection's job, not a pairwise ordering.
    ///
    /// Shared by [`Cards::sorted`](crate::domain::card::search_card::cards::Cards::sorted)
    /// and deck-entry sorting so every in-memory sort agrees.
    #[must_use]
    pub fn compare(self, a: &ScryfallData, b: &ScryfallData) -> Ordering {
        /// Parses an optional string stat, treating missing/non-numeric as MAX
        /// so those cards sort last in ascending order.
        fn stat_i32(v: Option<&str>) -> i32 {
            v.and_then(|s| s.parse::<i32>().ok()).unwrap_or(i32::MAX)
        }
        fn price_f64(v: Option<&str>) -> f64 {
            v.and_then(|s| s.parse::<f64>().ok()).unwrap_or(f64::MAX)
        }
        fn cmp_f64(a: f64, b: f64) -> Ordering {
            a.partial_cmp(&b).unwrap_or(Ordering::Equal)
        }

        match self {
            Self::Name => a.name.cmp(&b.name),
            Self::Cmc => cmp_f64(a.cmc.unwrap_or(f64::MAX), b.cmc.unwrap_or(f64::MAX)),
            Self::Power => stat_i32(a.power.as_deref()).cmp(&stat_i32(b.power.as_deref())),
            Self::Toughness => {
                stat_i32(a.toughness.as_deref()).cmp(&stat_i32(b.toughness.as_deref()))
            }
            Self::Rarity => a.rarity.cmp(&b.rarity),
            Self::ReleasedAt => a.released_at.cmp(&b.released_at),
            Self::PriceUsd => cmp_f64(
                price_f64(a.prices.usd.as_deref()),
                price_f64(b.prices.usd.as_deref()),
            ),
            Self::PriceEur => cmp_f64(
                price_f64(a.prices.eur.as_deref()),
                price_f64(b.prices.eur.as_deref()),
            ),
            Self::PriceTix => cmp_f64(
                price_f64(a.prices.tix.as_deref()),
                price_f64(b.prices.tix.as_deref()),
            ),
            // Lower rank = more played; unranked sorts last (ascending).
            Self::EdhrecRank => a
                .edhrec_rank
                .unwrap_or(i32::MAX)
                .cmp(&b.edhrec_rank.unwrap_or(i32::MAX)),
            // With no query to tier by, popularity then name.
            Self::BestMatch => a
                .edhrec_rank
                .unwrap_or(i32::MAX)
                .cmp(&b.edhrec_rank.unwrap_or(i32::MAX))
                .then_with(|| a.name.cmp(&b.name)),
            Self::CollectorNumber => {
                collector_order(&a.collector_number).cmp(&collector_order(&b.collector_number))
            }
            Self::Random => Ordering::Equal,
        }
    }
}

impl CardSortKey {
    /// [`compare`](Self::compare) in `direction`, except that a card with no
    /// price under a price key sorts last both ways.
    #[must_use]
    pub fn compare_in(
        self,
        a: &ScryfallData,
        b: &ScryfallData,
        direction: SortDirection,
    ) -> Ordering {
        match (self.lacks_price(a), self.lacks_price(b)) {
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            _ => {
                let ord = self.compare(a, b);
                match direction {
                    SortDirection::Ascending => ord,
                    SortDirection::Descending => ord.reverse(),
                }
            }
        }
    }

    /// Whether this is a price key and `data` has no readable price under it.
    fn lacks_price(self, data: &ScryfallData) -> bool {
        let price = match self {
            Self::PriceUsd => data.prices.usd.as_deref(),
            Self::PriceEur => data.prices.eur.as_deref(),
            Self::PriceTix => data.prices.tix.as_deref(),
            Self::Name
            | Self::Cmc
            | Self::Power
            | Self::Toughness
            | Self::Rarity
            | Self::ReleasedAt
            | Self::EdhrecRank
            | Self::Random
            | Self::BestMatch
            | Self::CollectorNumber => return false,
        };
        price.and_then(|s| s.parse::<f64>().ok()).is_none()
    }
}

/// A collector number's sort key: its leading digits as a number (none sorts last), then the
/// whole number as text, so `"99"` comes before `"100"` and `"7a"` after `"7"`.
fn collector_order(number: &str) -> (u64, &str) {
    let digits_end = number
        .char_indices()
        .find(|(_, c)| !c.is_ascii_digit())
        .map_or(number.len(), |(i, _)| i);
    let lead = number
        .get(..digits_end)
        .and_then(|digits| digits.parse::<u64>().ok())
        .unwrap_or(u64::MAX);
    (lead, number)
}

impl std::fmt::Display for CardSortKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Name => write!(f, "Name"),
            Self::Cmc => write!(f, "Mana value"),
            Self::Power => write!(f, "Power"),
            Self::Toughness => write!(f, "Toughness"),
            Self::Rarity => write!(f, "Rarity"),
            Self::ReleasedAt => write!(f, "Release Date"),
            Self::PriceUsd => write!(f, "Price (USD)"),
            Self::PriceEur => write!(f, "Price (EUR)"),
            Self::PriceTix => write!(f, "Price (TIX)"),
            Self::EdhrecRank => write!(f, "Popularity (EDHREC)"),
            Self::Random => write!(f, "Random"),
            Self::BestMatch => write!(f, "Best match"),
            Self::CollectorNumber => write!(f, "Collector number"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sort_picker_never_offers_best_match() {
        assert!(!CardSortKey::all().contains(&CardSortKey::BestMatch));
    }

    #[test]
    fn a_sort_picker_never_offers_collector_number() {
        assert!(!CardSortKey::all().contains(&CardSortKey::CollectorNumber));
    }

    #[test]
    fn collector_number_travels_by_its_name() {
        assert_eq!(
            serde_json::to_string(&CardSortKey::CollectorNumber).unwrap(),
            "\"CollectorNumber\""
        );
    }

    #[test]
    fn collector_numbers_compare_by_their_leading_digits() {
        let mut numbers = vec!["100", "7a", "★1", "99", "7", "10"];
        numbers.sort_by_key(|n| collector_order(n));
        assert_eq!(numbers, vec!["7", "7a", "10", "99", "100", "★1"]);
    }

    #[test]
    fn best_match_travels_by_its_name() {
        assert_eq!(
            serde_json::to_string(&CardSortKey::BestMatch).unwrap(),
            "\"BestMatch\""
        );
    }
}
