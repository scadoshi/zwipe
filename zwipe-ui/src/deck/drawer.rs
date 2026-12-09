//! The swipe screens' Deck drawer: the deck an Add or a Remove works on, as its title, its
//! targets, its command zone and the deck page's charts.

use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::deck_metrics::{DeckMetrics, deck_price};
use zwipe_core::domain::deck::{DeckEntry, DeckProfile, Format};

use super::command_zone::Slot;
use crate::deck_signals::{DeckFill, land_count};

/// The verb before the deck's name in the drawer's title.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Verb {
    /// Add's "Add to".
    AddTo,
    /// Remove's "Remove from".
    RemoveFrom,
}

impl Verb {
    /// The words before the name.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::AddTo => "Add to",
            Self::RemoveFrom => "Remove from",
        }
    }
}

/// A command zone card with its slot's label.
#[derive(Debug, Clone, PartialEq)]
pub struct ZoneCard {
    /// The card.
    pub card: Card,
    /// Its slot's label, such as Commander or Background.
    pub role: &'static str,
}

/// The command zone's cards in slot order, each with its slot's label.
#[must_use]
pub fn zone_cards(profile: &DeckProfile, cards: &[Card]) -> Vec<ZoneCard> {
    [
        (Slot::Commander, profile.commander_id),
        (Slot::Partner, profile.partner_commander_id),
        (Slot::Background, profile.background_id),
        (Slot::SignatureSpell, profile.signature_spell_id),
    ]
    .into_iter()
    .filter_map(|(slot, id)| {
        let id = id?;
        let card = cards.iter().find(|c| c.scryfall_data.id == id)?;
        Some(ZoneCard {
            card: card.clone(),
            role: slot.label(profile.format),
        })
    })
    .collect()
}

/// The deck's totals against its targets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Totals {
    /// The format, whose size and land default stand in for unset targets.
    pub format: Option<Format>,
    /// The main deck plus the command zone, counting copies.
    pub cards: i64,
    /// Lands on the main board.
    pub lands: i32,
    /// The deck's own land target.
    pub land_target: Option<i32>,
    /// The main board's and command zone's price.
    pub price: f64,
    /// The deck's price target.
    pub budget: Option<f64>,
    /// The currency of the price and the budget.
    pub currency: PriceCurrency,
}

impl Totals {
    /// The targets line: the cards against the format's size, the lands against the deck's
    /// target or the format's default, and the price against the budget, each alone where it
    /// has no target.
    #[must_use]
    pub fn line(&self) -> Vec<String> {
        let cards = DeckFill::new(self.format, self.cards).map_or_else(
            || counted(self.cards, "card"),
            |fill| format!("{} cards", fill.label()),
        );
        let lands = self
            .land_target
            .or_else(|| self.format.and_then(|f| f.default_land_target()))
            .map_or_else(
                || counted(i64::from(self.lands), "land"),
                |t| format!("{}/{t} lands", self.lands),
            );
        let price = self.currency.format_amount(self.price);
        let price = self.budget.filter(|b| *b > 0.0).map_or_else(
            || price.clone(),
            |b| format!("{price}/{}", self.currency.format_amount(b)),
        );
        vec![cards, lands, price]
    }
}

/// `count` of `noun`, the noun plural unless the count is one.
fn counted(count: i64, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{count} {noun}s")
    }
}

/// What the Deck drawer shows.
#[derive(Debug, Clone, PartialEq)]
pub struct DeckDrawer {
    /// The verb before the name.
    pub verb: Verb,
    /// The deck's name.
    pub name: String,
    /// The targets line.
    pub targets: Vec<String>,
    /// The command zone, in slot order.
    pub zone: Vec<ZoneCard>,
    /// The main board's charts.
    pub metrics: DeckMetrics,
}

/// The main deck plus the command zone of a deck whose profile is `profile`, counting copies.
#[must_use]
pub fn card_count(profile: &DeckProfile, entries: &[DeckEntry]) -> i64 {
    entries
        .iter()
        .filter(|e| e.deck_card.board.is_active())
        .fold(super::command_zone_size(profile), |total, e| {
            total.saturating_add(i64::from(*e.deck_card.quantity))
        })
}

/// The drawer for the loaded deck `profile`, its `entries` on every board and its command zone
/// `zone`, under `verb`.
#[must_use]
pub fn of_deck(
    verb: Verb,
    profile: &DeckProfile,
    entries: &[DeckEntry],
    zone: &[Card],
) -> DeckDrawer {
    let currency = profile.price_target_currency.unwrap_or(PriceCurrency::Usd);
    let totals = Totals {
        format: profile.format,
        cards: card_count(profile, entries),
        lands: land_count(entries),
        land_target: profile.land_target,
        price: deck_price(entries, zone, currency),
        budget: profile.price_target,
        currency,
    };
    DeckDrawer {
        verb,
        name: profile.name.to_string(),
        targets: totals.line(),
        zone: zone_cards(profile, zone),
        metrics: DeckMetrics::from_entries_and_command_zone(entries, zone),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{card, deck_profile};

    fn totals() -> Totals {
        Totals {
            format: Some(Format::Commander),
            cards: 47,
            lands: 8,
            land_target: None,
            price: 117.96,
            budget: None,
            currency: PriceCurrency::Usd,
        }
    }

    #[test]
    fn the_targets_read_against_the_format_s_size_and_land_default() {
        assert_eq!(totals().line(), ["47/100 cards", "8/37 lands", "$117.96"]);
    }

    #[test]
    fn a_set_target_and_budget_replace_the_defaults() {
        let set = Totals {
            land_target: Some(35),
            budget: Some(150.0),
            ..totals()
        };
        assert_eq!(
            set.line(),
            ["47/100 cards", "8/35 lands", "$117.96/$150.00"]
        );
    }

    #[test]
    fn a_deck_with_no_format_counts_alone() {
        let free = Totals {
            format: None,
            ..totals()
        };
        assert_eq!(free.line(), ["47 cards", "8 lands", "$117.96"]);
        let one = Totals {
            cards: 1,
            lands: 1,
            ..free
        };
        assert_eq!(one.line(), ["1 card", "1 land", "$117.96"]);
    }

    #[test]
    fn the_zone_reads_in_slot_order_with_each_role() {
        let (wilson, giants) = (card("Wilson"), card("Raised by Giants"));
        let mut profile = deck_profile("Bears");
        profile.format = Some(Format::Commander);
        profile.background_id = Some(giants.scryfall_data.id);
        profile.commander_id = Some(wilson.scryfall_data.id);
        let zone = zone_cards(&profile, &[giants, wilson]);
        let read: Vec<(&str, &str)> = zone
            .iter()
            .map(|z| (z.card.scryfall_data.name.as_str(), z.role))
            .collect();
        assert_eq!(
            read,
            [("Wilson", "Commander"), ("Raised by Giants", "Background")]
        );
    }

    #[test]
    fn the_verbs_read_as_the_title_says() {
        assert_eq!(Verb::AddTo.words(), "Add to");
        assert_eq!(Verb::RemoveFrom.words(), "Remove from");
    }
}
