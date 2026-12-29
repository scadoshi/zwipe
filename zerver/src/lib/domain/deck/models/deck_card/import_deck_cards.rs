//! Deck card import operation.
//!
//! The parse lives in `zwipe_core`; the service-layer error and the rows the
//! import writes live here.

use std::collections::HashMap;

use thiserror::Error;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_core::domain::card::search_card::card_filter::accent_fold;
use zwipe_core::domain::deck::Board;
use zwipe_core::domain::deck::requests::import_deck_cards::{self, NamedPrinting};

use crate::domain::card::models::cheapest_printing::CheapestPrinting;
use crate::domain::deck::models::deck::get_deck_profile::GetDeckProfileError;

/// Errors that can occur during deck card import.
#[derive(Debug, Error)]
pub enum ImportDeckCardsError {
    /// Requesting user doesn't own this deck.
    #[error("deck does not belong to requesting user")]
    Forbidden,
    /// Deck not found or inaccessible.
    #[error(transparent)]
    DeckNotFound(#[from] GetDeckProfileError),
    /// Import would exceed the maximum number of cards per deck (verified user).
    #[error("card limit reached (mainboard, maybeboard, and sideboard all count toward it)")]
    LimitReached,
    /// Import would exceed the unverified card limit.
    #[error("card limit reached across all boards, verify your email to unlock more")]
    UnverifiedLimitReached,
    /// Database operation failed.
    #[error(transparent)]
    Database(anyhow::Error),
}

/// Where an import row's printing came from, which decides whether it replaces
/// the printing of a card the deck already holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowPrinting {
    /// The import named this printing (a decklist's `(SET) number`, an
    /// Archidekt card id). It replaces the deck's printing of the card.
    Named,
    /// The printing picked for the card by its name and the finish the import marks. A card the deck already
    /// holds keeps its printing.
    Default,
}

/// The printings an import lands for cards whose lines name none it can use, by card
/// and finish.
#[derive(Debug, Clone, Default)]
pub struct CheapestPrintings {
    by_finish: HashMap<(Uuid, CardFinish), CheapestPrinting>,
}

impl CheapestPrintings {
    /// Records `pick` as the printing of `oracle_id` picked among those sold in `finish`.
    pub fn insert(&mut self, oracle_id: Uuid, finish: CardFinish, pick: CheapestPrinting) {
        self.by_finish.insert((oracle_id, finish), pick);
    }

    /// The printing a line for `oracle_id` marked `mark` lands. An unmarked line lands the
    /// card's cheapest nonfoil printing, or `default` when none has a price. A marked one lands
    /// the first of these the card has:
    ///
    /// 1. the cheapest printing with a price in that finish
    /// 2. the printing an unmarked line lands, when it is sold in that finish
    /// 3. the newest printing sold in that finish, promos last
    /// 4. the printing an unmarked line lands
    #[must_use]
    pub fn pick(&self, oracle_id: Uuid, mark: Option<CardFinish>, default: &ScryfallData) -> Uuid {
        let unmarked = self
            .by_finish
            .get(&(oracle_id, CardFinish::Nonfoil))
            .map_or(default, |pick| &pick.printing);
        mark.and_then(|finish| {
            self.by_finish
                .get(&(oracle_id, finish))
                .filter(|pick| pick.priced || !finish.is_sold(unmarked))
        })
        .map_or(unmarked.id, |pick| pick.printing.id)
    }
}

/// One deck card an import writes. Rows are unique by `oracle_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportRow {
    /// The printing to write.
    pub scryfall_data_id: Uuid,
    /// The card, across printings.
    pub oracle_id: Uuid,
    /// Copies, summed across the import's lines for this card.
    pub quantity: i32,
    /// The board the copies go on.
    pub board: Board,
    /// Whether the import named the printing.
    pub printing: RowPrinting,
    /// The finish the import marks for the copies (`*F*`, `*E*`), if any. The write keeps it
    /// only where the printing is sold in it, else stores the printing's default.
    pub finish: Option<CardFinish>,
}

/// Whether an import's name lookup tells "Séance" from "Seance".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Accents {
    /// They are two names.
    #[default]
    Kept,
    /// They are one name.
    Folded,
}

impl Accents {
    /// The spelling `name` is matched by: its [`import_deck_cards::name_key`], less any
    /// accents that are folded.
    #[must_use]
    pub fn key(self, name: &str) -> String {
        let key = import_deck_cards::name_key(name);
        match self {
            Self::Kept => key,
            Self::Folded => accent_fold::fold_accents(&key),
        }
    }
}

/// The cards an import's names can mean, by [`Accents::key`]. A name can
/// belong to more than one card, and the first of its cards is the one a line lands
/// unless it names a printing of another.
#[derive(Debug, Clone, Default)]
pub struct CardsByName<'c> {
    accents: Accents,
    /// Full name's key -> its cards, in the order they were given.
    full: HashMap<String, Vec<&'c Card>>,
    /// Front face of a double-faced name -> its cards, in the order they were given.
    front: HashMap<String, Vec<&'c Card>>,
}

impl<'c> CardsByName<'c> {
    /// Indexes `cards`, which come best first within a name.
    #[must_use]
    pub fn new(cards: &'c [Card], accents: Accents) -> Self {
        let mut by_name = Self {
            accents,
            ..Self::default()
        };
        for card in cards {
            let full = accents.key(&card.scryfall_data.name);
            if let Some(front) = import_deck_cards::dfc_front_face(&full) {
                by_name
                    .front
                    .entry(front.to_owned())
                    .or_default()
                    .push(card);
            }
            by_name.full.entry(full).or_default().push(card);
        }
        by_name
    }

    /// The cards `name` can mean: as written, then by its front face, so "A // B",
    /// "A / B" and "A" all find the same card. A full name wins over a front face.
    /// Empty when no card matches.
    #[must_use]
    pub fn find(&self, name: &str) -> &[&'c Card] {
        let key = self.accents.key(name);
        self.named(&key)
            .or_else(|| self.named(import_deck_cards::entry_front_face(&key)))
            .unwrap_or_default()
    }

    fn named(&self, key: &str) -> Option<&[&'c Card]> {
        self.full
            .get(key)
            .or_else(|| self.front.get(key))
            .map(Vec::as_slice)
    }
}

/// The printings an import's `(SET) number`s can name, by card and set, each
/// list in the order the import prefers (English, paper, non-promo, then
/// collector number).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NamedPrintings {
    /// `(oracle_id, lowercase set code)` -> `(scryfall_data_id, collector number)`.
    by_card_and_set: HashMap<(Uuid, String), Vec<(Uuid, String)>>,
}

impl NamedPrintings {
    /// Adds one printing after the ones already added for its card and set.
    pub fn insert(
        &mut self,
        oracle_id: Uuid,
        set_code: &str,
        scryfall_data_id: Uuid,
        collector_number: String,
    ) {
        self.by_card_and_set
            .entry((oracle_id, set_code.to_ascii_lowercase()))
            .or_default()
            .push((scryfall_data_id, collector_number));
    }

    /// The printing of `oracle_id` that `named` picks: the one with its
    /// collector number, else the first in its set when the number is missing
    /// or matches none. `None` when the card has no printing in that set, so
    /// the import keeps the default printing.
    #[must_use]
    pub fn pick(&self, oracle_id: Uuid, named: &NamedPrinting) -> Option<Uuid> {
        self.pick_numbered(oracle_id, named).or_else(|| {
            let (id, _) = self.in_set(oracle_id, named)?.first()?;
            Some(*id)
        })
    }

    /// The `(oracle_id, scryfall_data_id)` that `named` picks among cards sharing a
    /// name: the card with its collector number, else the first card with a printing in
    /// its set. `None` when none of them has a printing in that set.
    #[must_use]
    pub fn pick_among(&self, oracle_ids: &[Uuid], named: &NamedPrinting) -> Option<(Uuid, Uuid)> {
        oracle_ids
            .iter()
            .find_map(|&oracle_id| Some((oracle_id, self.pick_numbered(oracle_id, named)?)))
            .or_else(|| {
                oracle_ids
                    .iter()
                    .find_map(|&oracle_id| Some((oracle_id, self.pick(oracle_id, named)?)))
            })
    }

    /// The printing of `oracle_id` with both the set and the collector number of `named`.
    fn pick_numbered(&self, oracle_id: Uuid, named: &NamedPrinting) -> Option<Uuid> {
        let number = named.collector_number.as_deref()?;
        self.in_set(oracle_id, named)?
            .iter()
            .find(|(_, collector)| collector.eq_ignore_ascii_case(number))
            .map(|(id, _)| *id)
    }

    fn in_set(&self, oracle_id: Uuid, named: &NamedPrinting) -> Option<&[(Uuid, String)]> {
        self.by_card_and_set
            .get(&(oracle_id, named.set_code.clone()))
            .map(Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folded_key_is_one_for_every_spelling() {
        for typed in [
            "Lim-D\u{fb}l's Vault",
            "Lim-Du\u{302}l's  Vault",
            "LIM-DUL\u{2019}S VAULT",
        ] {
            assert_eq!(Accents::Folded.key(typed), "lim-dul's vault", "{typed}");
        }
        assert_eq!(Accents::Kept.key("S\u{e9}ance"), "s\u{e9}ance");
    }

    fn named(set_code: &str, collector_number: Option<&str>) -> NamedPrinting {
        NamedPrinting {
            set_code: set_code.to_owned(),
            collector_number: collector_number.map(str::to_owned),
        }
    }

    #[test]
    fn a_named_printing_picks_its_set_and_number() {
        let card = Uuid::from_u128(1);
        let (isd_51, isd_51a, inr_60) = (
            Uuid::from_u128(10),
            Uuid::from_u128(11),
            Uuid::from_u128(12),
        );
        let mut printings = NamedPrintings::default();
        printings.insert(card, "ISD", isd_51, "51".to_owned());
        printings.insert(card, "isd", isd_51a, "51a".to_owned());
        printings.insert(card, "inr", inr_60, "60".to_owned());

        assert_eq!(
            printings.pick(card, &named("isd", Some("51A"))),
            Some(isd_51a)
        );
        assert_eq!(
            printings.pick(card, &named("inr", Some("60"))),
            Some(inr_60)
        );
        assert_eq!(
            printings.pick(card, &named("isd", None)),
            Some(isd_51),
            "no number takes the set's first printing"
        );
        assert_eq!(
            printings.pick(card, &named("isd", Some("999"))),
            Some(isd_51),
            "a number the set lacks takes the set's first printing"
        );
        assert_eq!(
            printings.pick(card, &named("m10", Some("51"))),
            None,
            "a set the card was never in falls back to the default printing"
        );
        assert_eq!(
            printings.pick(Uuid::from_u128(2), &named("isd", Some("51"))),
            None,
            "another card's printing never matches"
        );
    }
}
