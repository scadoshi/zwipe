//! What a deck is missing from the user's collection: each card's copies short of what the deck
//! plays, the deck page's Collection row (how many copies, what they cost, Only missing and Buy
//! missing) and each missing row's `Missing N` tag, which buys those copies.
//!
//! The deck plays its main board and its command zone; the maybeboard and the sideboard aren't
//! asked for, so they are never missing. A card counts as owned whichever printing the collection
//! holds, so the counts are by oracle id. The client fetches the collection's copies of the deck's
//! cards and hands them in as [`Owned`].

use std::collections::{BTreeMap, HashMap};

use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::{DeckEntry, deck_metrics};
use zwipe_core::http::contracts::collection::HttpDeckOwned;

use crate::buy::StoreCard;
use crate::deck_cards::Zone;

/// The Collection row's label chip.
pub const COLLECTION: &str = "Collection";

/// The chip that narrows the list to the missing cards.
pub const ONLY_MISSING: &str = "Only missing";

/// The cart chip that sends every missing card to a store, and its store dialog's title.
pub const BUY_MISSING: &str = "Buy missing";

/// The store dialog's body for the missing cards.
pub const BUY_MISSING_BODY: &str = "Buy the cards your collection is missing for this deck.";

/// The store dialog's title for one card's missing copies.
pub const BUY_MISSING_CARD: &str = "Buy the missing copies";

/// The store dialog's body for the `copies` missing copies of the card `name`.
#[must_use]
pub fn missing_card_body(name: &str, copies: u32) -> String {
    let noun = if copies == 1 { "copy" } else { "copies" };
    format!("Buy the {copies} missing {noun} of {name} from a retailer.")
}

/// The chip and the row tag for `copies` missing copies: `Missing 3`.
#[must_use]
pub fn missing_label(copies: u32) -> String {
    format!("Missing {copies}")
}

/// The collection's copies of a deck's cards, by oracle id; a card it lacks holds none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Owned(BTreeMap<Uuid, u32>);

impl Owned {
    /// The copies of the card `oracle_id` the collection holds.
    #[must_use]
    pub fn copies(&self, oracle_id: Uuid) -> u32 {
        self.0.get(&oracle_id).copied().unwrap_or(0)
    }
}

impl From<HttpDeckOwned> for Owned {
    fn from(reply: HttpDeckOwned) -> Self {
        Self(reply.owned)
    }
}

/// What the deck is missing: each card's copies short, by oracle id, with the card the deck plays
/// it as, in the order the deck lists them (the command zone first).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Missing {
    cards: Vec<(Uuid, Card, u32)>,
}

impl Missing {
    /// What `entries` and `zone` are missing from `owned`: each card the main board or the
    /// command zone plays more copies of than the collection holds, with how many short. A card
    /// on the main board twice (two printings) is asked for once, its copies summed.
    #[must_use]
    pub fn of(entries: &[DeckEntry], zone: &Zone, owned: &Owned) -> Self {
        let mut wanted: Vec<(Uuid, Card, u32)> = Vec::new();
        let mut at: HashMap<Uuid, usize> = HashMap::new();
        let zone_cards = zone.to_cards();
        let played = zone_cards
            .iter()
            .filter_map(|card| card.scryfall_data.oracle_id.map(|oracle| (oracle, card, 1)))
            .chain(
                entries
                    .iter()
                    .filter(|e| e.deck_card.board.is_active())
                    .map(|e| {
                        let copies = u32::try_from(*e.deck_card.quantity).unwrap_or(0);
                        (e.deck_card.oracle_id, &e.card, copies)
                    }),
            );
        for (oracle, card, copies) in played {
            if let Some(held) = at.get(&oracle).and_then(|i| wanted.get_mut(*i)) {
                held.2 = held.2.saturating_add(copies);
            } else {
                at.insert(oracle, wanted.len());
                wanted.push((oracle, card.clone(), copies));
            }
        }
        let cards = wanted
            .into_iter()
            .filter_map(|(oracle, card, copies)| {
                let short = copies.saturating_sub(owned.copies(oracle));
                (short > 0).then_some((oracle, card, short))
            })
            .collect();
        Self { cards }
    }

    /// The copies of the card `oracle_id` the deck is short; 0 for a card it has enough of or
    /// doesn't play.
    #[must_use]
    pub fn short(&self, oracle_id: Uuid) -> u32 {
        self.cards
            .iter()
            .find(|(oracle, _, _)| *oracle == oracle_id)
            .map_or(0, |(_, _, short)| *short)
    }

    /// Each missing card's copies short, by oracle id.
    #[must_use]
    pub fn by_oracle(&self) -> HashMap<Uuid, u32> {
        self.cards
            .iter()
            .map(|(oracle, _, short)| (*oracle, *short))
            .collect()
    }

    /// Every missing copy.
    #[must_use]
    pub fn copies(&self) -> u32 {
        self.cards
            .iter()
            .fold(0, |sum, (_, _, short)| sum.saturating_add(*short))
    }

    /// Whether nothing is missing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    /// What the missing copies cost in `currency`, each at the printing the deck plays; `None`
    /// when none has a price in it.
    #[must_use]
    pub fn price(&self, currency: PriceCurrency) -> Option<String> {
        let mut priced = false;
        let mut sum = 0.0_f64;
        for (_, card, short) in &self.cards {
            if let Some(each) = deck_metrics::card_price(&card.scryfall_data, currency) {
                priced = true;
                sum += each * f64::from(*short);
            }
        }
        priced.then(|| currency.format_amount(sum))
    }

    /// The missing cards for a store, each with its copies short and its printing's
    /// `TCGplayer` id.
    #[must_use]
    pub fn store_cards(&self) -> Vec<StoreCard<'_>> {
        self.cards
            .iter()
            .map(|(_, card, short)| {
                (
                    i32::try_from(*short).unwrap_or(i32::MAX),
                    card.scryfall_data.name.as_str(),
                    card.scryfall_data.tcgplayer_id,
                )
            })
            .collect()
    }
}

/// `entries` narrowed to the main board's missing cards when `missing_only`; every entry
/// otherwise.
#[must_use]
pub fn shown_missing(
    entries: &[DeckEntry],
    missing: &Missing,
    missing_only: bool,
) -> Vec<DeckEntry> {
    entries
        .iter()
        .filter(|e| {
            !missing_only
                || (e.deck_card.board.is_active() && missing.short(e.deck_card.oracle_id) > 0)
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::deck::{Board, Quantity};

    use super::*;
    use crate::test_support::{card, deck, deck_profile};

    /// A deck of `cards` with their copies on `board`s, and `owned` copies held by card name.
    fn missing(
        cards: &[(&str, i32, Board)],
        zone: Option<&str>,
        owned: &[(&str, u32)],
    ) -> (Vec<DeckEntry>, Zone, Missing) {
        let built: Vec<Card> = cards.iter().map(|(name, _, _)| card(name)).collect();
        let mut d = deck(deck_profile("Hazel"), built);
        for (entry, (_, copies, board)) in d.entries.iter_mut().zip(cards) {
            entry.deck_card.quantity = Quantity::new(*copies).unwrap();
            entry.deck_card.board = *board;
        }
        let zone = Zone {
            commander: zone.map(card),
            ..Zone::default()
        };
        let mut held = BTreeMap::new();
        for (name, copies) in owned {
            let oracle = d
                .entries
                .iter()
                .map(|e| &e.card)
                .chain(zone.commander.iter())
                .find(|c| c.scryfall_data.name == *name)
                .and_then(|c| c.scryfall_data.oracle_id)
                .unwrap();
            held.insert(oracle, *copies);
        }
        let owned = Owned::from(HttpDeckOwned { owned: held });
        let missing = Missing::of(&d.entries, &zone, &owned);
        (d.entries, zone, missing)
    }

    fn named(missing: &Missing) -> Vec<(&str, u32)> {
        missing
            .cards
            .iter()
            .map(|(_, card, short)| (card.scryfall_data.name.as_str(), *short))
            .collect()
    }

    #[test]
    fn a_card_is_missing_the_copies_the_collection_is_short() {
        let (_, _, missing) = missing(
            &[
                ("Forest", 8, Board::Deck),
                ("Sol Ring", 1, Board::Deck),
                ("Lightning Bolt", 1, Board::Deck),
            ],
            None,
            &[("Forest", 5), ("Sol Ring", 2)],
        );
        assert_eq!(named(&missing), [("Forest", 3), ("Lightning Bolt", 1)]);
        assert_eq!(missing.copies(), 4);
        assert_eq!(missing_label(missing.copies()), "Missing 4");
    }

    #[test]
    fn the_command_zone_counts_and_the_maybe_and_side_boards_never_do() {
        let (_, _, missing) = missing(
            &[
                ("Island", 1, Board::Maybeboard),
                ("Swamp", 2, Board::Sideboard),
                ("Forest", 1, Board::Deck),
            ],
            Some("Hazel of the Rootbloom"),
            &[("Forest", 1)],
        );
        assert_eq!(named(&missing), [("Hazel of the Rootbloom", 1)]);
    }

    #[test]
    fn an_empty_collection_misses_every_card_the_deck_plays() {
        let (_, _, missing) = missing(&[("Forest", 8, Board::Deck)], Some("Hazel"), &[]);
        assert_eq!(named(&missing), [("Hazel", 1), ("Forest", 8)]);
        let store: Vec<(i32, &str)> = missing
            .store_cards()
            .iter()
            .map(|(q, n, _)| (*q, *n))
            .collect();
        assert_eq!(
            store,
            [(1, "Hazel"), (8, "Forest")],
            "each with its copies short"
        );
    }

    #[test]
    fn only_missing_keeps_the_main_board_s_missing_cards() {
        let (entries, _, missing) = missing(
            &[
                ("Forest", 8, Board::Deck),
                ("Sol Ring", 1, Board::Deck),
                ("Island", 1, Board::Maybeboard),
            ],
            None,
            &[("Forest", 5), ("Sol Ring", 1)],
        );
        let names = |shown: Vec<DeckEntry>| -> Vec<String> {
            shown
                .into_iter()
                .map(|e| e.card.scryfall_data.name)
                .collect()
        };
        assert_eq!(names(shown_missing(&entries, &missing, true)), ["Forest"]);
        assert_eq!(names(shown_missing(&entries, &missing, false)).len(), 3);
    }

    #[test]
    fn nothing_missing_has_no_price_and_no_copies() {
        let (_, _, missing) = missing(&[("Forest", 1, Board::Deck)], None, &[("Forest", 4)]);
        assert!(missing.is_empty());
        assert_eq!(missing.copies(), 0);
        assert_eq!(missing.price(PriceCurrency::default()), None);
    }
}
