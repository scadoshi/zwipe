//! The swipe screens' Deck drawer: the deck an Add or a Remove works on, as its title, its
//! targets, its command zone and the deck page's charts.

use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::deck_metrics::{DeckMetrics, deck_price};
use zwipe_core::domain::deck::{DeckEntry, DeckProfile, Format, TargetKind};

use super::command_zone::Slot;
use crate::deck_signals::{DeckFill, land_count};

/// The verb before the deck's name in the drawer's title.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Verb {
    /// Add's "Add to".
    AddTo,
    /// Remove's "Remove from".
    RemoveFrom,
    /// Cuts' "Cuts from".
    CutsFrom,
}

impl DeckDrawer {
    /// The title: the verb, then the deck's name.
    #[must_use]
    pub fn title(&self) -> String {
        format!("{} {}", self.verb.words(), self.name)
    }
}

impl Verb {
    /// The words before the name.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::AddTo => "Add to",
            Self::RemoveFrom => "Remove from",
            Self::CutsFrom => "Cuts from",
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
        self.line_against(
            self.land_target
                .or_else(|| self.format.and_then(|f| f.default_land_target())),
        )
    }

    /// [`Totals::line`] with the lands against `land_goal`, or alone when it is `None`, as for a deck with its land target off.
    #[must_use]
    pub fn line_against(&self, land_goal: Option<i32>) -> Vec<String> {
        let cards = DeckFill::new(self.format, self.cards).map_or_else(
            || counted(self.cards, "card"),
            |fill| format!("{} cards", fill.label()),
        );
        let lands = land_goal.map_or_else(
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
    /// Whether the count is under or over what the format allows, as the deck page marks it.
    pub off_size: bool,
    /// The count against the format's fixed size, which the dock's opener shows; `None` when
    /// the format has no fixed size.
    pub fill: Option<DeckFill>,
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
    let cards = card_count(profile, entries);
    let totals = Totals {
        format: profile.format,
        cards,
        lands: land_count(entries),
        land_target: profile.own_target(TargetKind::Lands).map(i32::from),
        price: deck_price(entries, zone, currency),
        budget: profile.price_target,
        currency,
    };
    DeckDrawer {
        verb,
        name: profile.name.to_string(),
        targets: totals.line_against(profile.target(TargetKind::Lands).map(i32::from)),
        off_size: !super::count_fits(profile, cards),
        fill: DeckFill::new(profile.format, cards),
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
    fn partners_and_a_signature_spell_read_in_slot_order_and_a_missing_card_is_skipped() {
        let (a, b, spell) = (card("Tymna"), card("Thrasios"), card("Opt"));
        let mut profile = deck_profile("Pair");
        profile.format = Some(Format::Commander);
        profile.signature_spell_id = Some(spell.scryfall_data.id);
        profile.partner_commander_id = Some(b.scryfall_data.id);
        profile.commander_id = Some(a.scryfall_data.id);
        let roles: Vec<String> = zone_cards(&profile, &[spell, b.clone(), a])
            .into_iter()
            .map(|z| z.card.scryfall_data.name)
            .collect();
        assert_eq!(roles, ["Tymna", "Thrasios", "Opt"]);
        let mut none = deck_profile("Bare");
        none.partner_commander_id = Some(b.scryfall_data.id);
        assert!(zone_cards(&none, &[]).is_empty(), "no card fetched, no row");
        assert!(
            zone_cards(&deck_profile("Bare"), &[b]).is_empty(),
            "no commander set"
        );
    }

    #[test]
    fn a_zero_budget_reads_as_no_budget() {
        let zero = Totals {
            budget: Some(0.0),
            ..totals()
        };
        assert_eq!(zero.line()[2], "$117.96");
    }

    #[test]
    fn the_title_is_the_verb_then_the_name_and_the_fill_needs_a_fixed_size() {
        let mut profile = deck_profile("Bears");
        let drawer = of_deck(Verb::RemoveFrom, &profile, &[], &[]);
        assert_eq!(drawer.title(), "Remove from Bears");
        assert_eq!(drawer.fill, None, "no format, no fixed size");
        profile.format = Some(Format::Commander);
        let fill = of_deck(Verb::AddTo, &profile, &[], &[]).fill;
        assert_eq!(fill.map(|f| f.label()).as_deref(), Some("0/100"));
    }

    #[test]
    fn the_verbs_read_as_the_title_says() {
        assert_eq!(Verb::AddTo.words(), "Add to");
        assert_eq!(Verb::RemoveFrom.words(), "Remove from");
        assert_eq!(Verb::CutsFrom.words(), "Cuts from");
    }

    #[test]
    fn a_land_target_that_is_off_leaves_the_land_count_alone() {
        let mut profile = crate::test_support::deck_profile("Off");
        profile.format = Some(Format::Commander);
        let lands =
            |profile: &DeckProfile| of_deck(Verb::AddTo, profile, &[], &[]).targets[1].clone();
        assert_eq!(lands(&profile), "0/37 lands");
        profile.targets_off = [zwipe_core::domain::deck::TargetKind::Lands]
            .into_iter()
            .collect();
        assert_eq!(lands(&profile), "0 lands");
    }
}
