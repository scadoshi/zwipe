//! What the card screens tell the user as a deck changes: the main board's land count against its land target, its price against its budget, and its size against its format's fixed size.

use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::deck_metrics::{budget_tier, card_price};
use zwipe_core::domain::deck::{DeckEntry, Format};

/// How loud a signal is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Good news, such as a target reached.
    Info,
    /// Worth a look, such as going over budget.
    Warning,
}

/// Lands on the main board, counting copies.
#[must_use]
pub fn land_count(entries: &[DeckEntry]) -> i32 {
    entries
        .iter()
        .filter(|e| e.deck_card.board.is_active() && e.card.scryfall_data.is_land())
        .fold(0, |total, e| total.saturating_add(*e.deck_card.quantity))
}

/// The land toast when the count crosses an explicit target: up to it, "Land target reached", and when `both_ways`, down below it, "Below land target".
#[must_use]
pub fn land_crossing(
    target: Option<i32>,
    before: i32,
    after: i32,
    direction: Crossing,
) -> Option<(Level, String)> {
    let target = target?;
    let up = before < target && after >= target;
    let down = before >= target && after < target;
    match direction {
        Crossing::Up | Crossing::Both if up => {
            Some((Level::Info, format!("Land target reached ({target})")))
        }
        Crossing::Down | Crossing::Both if down => {
            Some((Level::Warning, format!("Below land target ({target})")))
        }
        Crossing::Up | Crossing::Down | Crossing::Both => None,
    }
}

/// Which land crossings a screen announces: Add only up, Remove only down, the deck cards view both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Crossing {
    /// Only reaching the target.
    Up,
    /// Only dropping below it.
    Down,
    /// Both ways.
    Both,
}

/// The budget toast when the total moves into a higher band (50, 75, 100 percent): a warning at or over the budget, else info.
#[must_use]
pub fn budget_crossing(
    budget: Option<f64>,
    currency: PriceCurrency,
    before: f64,
    after: f64,
) -> Option<(Level, String)> {
    let budget = budget.filter(|b| *b > 0.0)?;
    if budget_tier(budget, after) <= budget_tier(budget, before) {
        return None;
    }
    let pct = after / budget * 100.0;
    let message = format!(
        "Deck at {pct:.0}% of your {} budget",
        currency.format_amount(budget)
    );
    let level = if after >= budget {
        Level::Warning
    } else {
        Level::Info
    };
    Some((level, message))
}

/// How close to the format's fixed size the swipe docks' deck count turns to the warning color: within this many cards, or past it.
pub const NEAR_FULL: i64 = 5;

/// The deck's size against its format's fixed size, which the swipe docks show as `97/100`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeckFill {
    /// The main deck plus the command zone.
    pub count: i64,
    /// The format's fixed size.
    pub limit: i64,
}

impl DeckFill {
    /// The fill of a deck in `format` holding `count` cards. `None` when the deck has no format or its format no fixed size.
    #[must_use]
    pub fn new(format: Option<Format>, count: i64) -> Option<Self> {
        let limit = format?.max_cards()?;
        Some(Self {
            count,
            limit: i64::from(limit),
        })
    }

    /// `97/100`.
    #[must_use]
    pub fn label(&self) -> String {
        format!("{}/{}", self.count, self.limit)
    }

    /// Whether the count is within [`NEAR_FULL`] of the limit or past it, where it shows in the warning color.
    #[must_use]
    pub fn is_near(&self) -> bool {
        self.count >= self.limit.saturating_sub(NEAR_FULL)
    }
}

/// The warning when the count reaches the format's fixed size: `Deck is full: 100/100`. It only warns; the add stands.
#[must_use]
pub fn full_crossing(format: Option<Format>, before: i64, after: i64) -> Option<(Level, String)> {
    let fill = DeckFill::new(format, after)?;
    (before < fill.limit && after >= fill.limit)
        .then(|| (Level::Warning, format!("Deck is full: {}", fill.label())))
}

/// One copy's price toward the budget: its price in the currency, or nothing.
#[must_use]
pub fn price_of(card: &Card, currency: PriceCurrency) -> f64 {
    card_price(&card.scryfall_data, currency).unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::deck::{Board, Quantity};

    use super::*;
    use crate::test_support::{card, deck, deck_profile};

    #[test]
    fn the_fill_shows_only_for_a_fixed_size_and_warns_within_five() {
        assert_eq!(DeckFill::new(None, 40), None, "no format");
        assert_eq!(
            DeckFill::new(Some(Format::Standard), 60),
            None,
            "no fixed size"
        );
        let fill = DeckFill::new(Some(Format::Commander), 94).unwrap();
        assert_eq!(fill.label(), "94/100");
        assert!(!fill.is_near());
        assert!(
            DeckFill::new(Some(Format::Commander), 95)
                .unwrap()
                .is_near()
        );
        assert!(
            DeckFill::new(Some(Format::Commander), 101)
                .unwrap()
                .is_near()
        );
        assert_eq!(
            DeckFill::new(Some(Format::Oathbreaker), 3).unwrap().label(),
            "3/60"
        );
    }

    #[test]
    fn full_warns_once_on_reaching_the_size() {
        let commander = Some(Format::Commander);
        assert_eq!(
            full_crossing(commander, 99, 100),
            Some((Level::Warning, "Deck is full: 100/100".to_owned()))
        );
        assert_eq!(full_crossing(commander, 98, 99), None);
        assert_eq!(full_crossing(commander, 100, 101), None, "already full");
        assert_eq!(full_crossing(Some(Format::Modern), 59, 60), None);
    }

    #[test]
    fn lands_count_copies_on_the_main_board_only() {
        let mut forest = card("Forest");
        forest.scryfall_data.type_line = Some("Basic Land — Forest".to_owned());
        let mut d = deck(
            deck_profile("Lands"),
            vec![forest.clone(), forest, card("Elf")],
        );
        d.entries[0].deck_card.quantity = Quantity::new(3).unwrap();
        d.entries[1].deck_card.board = Board::Maybeboard;
        assert_eq!(land_count(&d.entries), 3);
    }

    #[test]
    fn land_crossings_fire_once_per_direction() {
        assert_eq!(land_crossing(None, 9, 10, Crossing::Both), None);
        assert_eq!(
            land_crossing(Some(10), 9, 10, Crossing::Up),
            Some((Level::Info, "Land target reached (10)".to_owned()))
        );
        assert_eq!(land_crossing(Some(10), 10, 11, Crossing::Both), None);
        assert_eq!(land_crossing(Some(10), 10, 9, Crossing::Up), None);
        assert_eq!(
            land_crossing(Some(10), 10, 9, Crossing::Down),
            Some((Level::Warning, "Below land target (10)".to_owned()))
        );
        assert_eq!(land_crossing(Some(10), 9, 10, Crossing::Down), None);
    }

    #[test]
    fn budget_toasts_only_when_the_band_rises() {
        assert_eq!(budget_crossing(None, PriceCurrency::Usd, 0.0, 99.0), None);
        assert_eq!(
            budget_crossing(Some(100.0), PriceCurrency::Usd, 40.0, 55.5),
            Some((Level::Info, "Deck at 56% of your $100.00 budget".to_owned()))
        );
        assert_eq!(
            budget_crossing(Some(100.0), PriceCurrency::Usd, 55.0, 60.0),
            None
        );
        assert_eq!(
            budget_crossing(Some(100.0), PriceCurrency::Eur, 80.0, 100.0).map(|c| c.0),
            Some(Level::Warning)
        );
        assert_eq!(
            budget_crossing(Some(100.0), PriceCurrency::Usd, 90.0, 40.0),
            None
        );
    }

    #[test]
    fn a_card_without_a_price_adds_nothing() {
        let mut c = card("Bolt");
        c.scryfall_data.prices.usd = None;
        c.scryfall_data.prices.usd_foil = None;
        c.scryfall_data.prices.usd_etched = None;
        assert!(price_of(&c, PriceCurrency::Usd).abs() < f64::EPSILON);
    }

    #[test]
    fn a_printing_with_no_usd_price_counts_zero_and_shows_no_usd_chip() {
        // A foil-only printing, as Judge Gift Cards' Edgar Markov: its foil
        // price neither counts toward the deck nor shows as its price.
        let mut edgar = card("Edgar Markov");
        edgar.scryfall_data.prices.usd = None;
        edgar.scryfall_data.prices.usd_foil = Some("112.50".to_owned());
        edgar.scryfall_data.prices.eur = None;
        edgar.scryfall_data.prices.tix = Some("6.81".to_owned());
        let mut forest = card("Forest");
        forest.scryfall_data.prices.usd = Some("0.25".to_owned());
        let entries = deck(deck_profile("Surfer test"), vec![forest]).entries;

        assert!(price_of(&edgar, PriceCurrency::Usd).abs() < f64::EPSILON);
        let total = zwipe_core::domain::deck::deck_metrics::deck_price(
            &entries,
            std::slice::from_ref(&edgar),
            PriceCurrency::Usd,
        );
        assert!((total - 0.25).abs() < f64::EPSILON);
        assert_eq!(
            crate::card::info::prices(&edgar.scryfall_data),
            vec!["6.81 TIX".to_owned()]
        );
    }
}
