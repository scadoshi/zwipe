//! The per-deck undo log every card screen records into and the deck cards view's Undo walks back, newest first.
//!
//! The Add and Remove screens keep their own gesture undo, and reconcile through this log: before reversing a swipe they take its entry back with [`UndoStore::take_newest`]. `Some` means the change still stands, so they send the reversing call. `None` with the world already reversed means the deck cards Undo did it first, so they skip the call. `None` with the change still standing means the entry aged out of the cap, so they reverse anyway.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::deck::{Board, DeckEntry};

use crate::deck::form::Slot;

/// Entries kept per deck; the oldest drop first.
pub const MAX_UNDO_ACTIONS: usize = 100;

/// The toast when the call that reverses a swipe fails.
pub const UNDO_FAILED: &str = "Couldn't undo that";

/// One change to a deck, with what its undo needs.
#[derive(Debug, Clone, PartialEq)]
pub enum UndoAction {
    /// A card was added; undo deletes it.
    Added {
        /// The card's printing ID.
        card_id: Uuid,
        /// Its name, for the undo toast.
        card_name: String,
    },
    /// A card was removed; undo puts it back on its board at `baseline` copies.
    Removed {
        /// The removed entry, board and all.
        entry: Box<DeckEntry>,
        /// The copies it had.
        baseline: i32,
    },
    /// A burst of quantity taps landed; undo applies `-net`.
    QuantityChanged {
        /// The card's printing ID.
        card_id: Uuid,
        /// Its name, for the undo toast.
        card_name: String,
        /// The burst's net change in copies.
        net: i32,
        /// The copies before the burst.
        baseline: i32,
    },
    /// A card moved boards; undo moves it back to `from`.
    MovedBoard {
        /// The card's printing ID.
        card_id: Uuid,
        /// Its name, for the undo toast.
        card_name: String,
        /// The board it left.
        from: Board,
        /// Its star time when the move took it off the main board, which drops the star; undo stars it again. `None` when it had none or stayed on the main board.
        starred: Option<DateTime<Utc>>,
    },
    /// A card was starred or unstarred; undo puts its star back as `before` had it.
    MvpToggled {
        /// The card's printing ID.
        card_id: Uuid,
        /// Its name, for the undo toast.
        card_name: String,
        /// Its star time before the toggle; `None` when it was not starred.
        before: Option<DateTime<Utc>>,
    },
    /// A card was flagged or unflagged; undo puts its flag back as `before` had it.
    FlagToggled {
        /// The card's printing ID.
        card_id: Uuid,
        /// Its name, for the undo toast.
        card_name: String,
        /// Whether it was flagged before the toggle.
        before: bool,
    },
    /// A deck card changed printing; undo restores `old_card`.
    PrintingChanged {
        /// The printing before the change.
        old_card: Box<Card>,
        /// The copy's finish before the change.
        old_finish: CardFinish,
        /// The new printing's ID, the old one's for a change of finish alone.
        new_id: Uuid,
    },
    /// A command zone card changed printing; undo writes `old_card` back to the deck's slot.
    CommandZonePrintingChanged {
        /// The slot whose printing changed.
        slot: Slot,
        /// The printing before the change.
        old_card: Box<Card>,
        /// The new printing's ID.
        new_id: Uuid,
    },
    /// A card went to another deck through Send to, recorded on the deck it was sent from;
    /// undo takes it back out of `deck_id`, leaving this deck as it is.
    SentTo {
        /// The card's printing ID.
        card_id: Uuid,
        /// Its name, for the undo toast.
        card_name: String,
        /// The deck it went to.
        deck_id: Uuid,
        /// That deck's name, for the undo toast.
        deck_name: String,
        /// The board it went to.
        board: Board,
        /// The copies it sent, the most undo takes back.
        copies: i32,
    },
}

impl UndoAction {
    /// The undo for taking card `card` out of a deck listing `entries`: its row as it stands,
    /// put back at the copies it has. `None` when the deck lacks the card.
    #[must_use]
    pub fn removal(entries: &[DeckEntry], card: Uuid) -> Option<Self> {
        let entry = entries
            .iter()
            .find(|e| e.deck_card.scryfall_data_id == card)?
            .clone();
        let baseline = *entry.deck_card.quantity;
        Some(Self::Removed {
            entry: Box::new(entry),
            baseline,
        })
    }
}

/// The `board` of a create request that puts a card back on `board`: `None` for the main deck, which is the server's default.
#[must_use]
pub fn create_board_field(board: Board) -> Option<String> {
    match board {
        Board::Deck => None,
        other @ (Board::Maybeboard | Board::Sideboard) => Some(other.display_name().to_owned()),
    }
}

/// Appends `action`, dropping the oldest past [`MAX_UNDO_ACTIONS`]. Generic so a client keeping its own action type caps its log the same way.
pub fn push_capped<T>(log: &mut Vec<T>, action: T) {
    log.push(action);
    let overflow = log.len().saturating_sub(MAX_UNDO_ACTIONS);
    log.drain(..overflow);
}

/// Removes and returns the newest entry `matches` picks.
fn take_newest_in(
    log: &mut Vec<UndoAction>,
    matches: impl Fn(&UndoAction) -> bool,
) -> Option<UndoAction> {
    let at = log.iter().rposition(matches)?;
    Some(log.remove(at))
}

/// Drops from `log` the removals of cards `in_deck` holds again, which the server's rows say
/// never happened or were undone, and every removal of a card but its newest, which a restore
/// in between undid.
pub fn drop_removals_of(log: &mut Vec<UndoAction>, in_deck: &[Uuid]) {
    let mut seen = Vec::new();
    log.reverse();
    log.retain(|action| {
        let UndoAction::Removed { entry, .. } = action else {
            return true;
        };
        let id = entry.card.scryfall_data.id;
        let keep = !in_deck.contains(&id) && !seen.contains(&id);
        seen.push(id);
        keep
    });
    log.reverse();
}

/// Every deck's undo log.
#[derive(Debug, Default)]
pub struct UndoStore {
    entries: HashMap<Uuid, Vec<UndoAction>>,
}

impl UndoStore {
    /// The deck's log, oldest first.
    pub fn log(&self, deck_id: Uuid) -> &[UndoAction] {
        self.entries.get(&deck_id).map_or(&[], Vec::as_slice)
    }

    /// Whether the deck has nothing to undo.
    #[must_use]
    pub fn is_empty(&self, deck_id: Uuid) -> bool {
        self.log(deck_id).is_empty()
    }

    /// Records a change to the deck, dropping the oldest past [`MAX_UNDO_ACTIONS`].
    pub fn push(&mut self, deck_id: Uuid, action: UndoAction) {
        push_capped(self.entries.entry(deck_id).or_default(), action);
    }

    /// Takes the deck's newest entry off its log.
    pub fn pop(&mut self, deck_id: Uuid) -> Option<UndoAction> {
        self.entries.get_mut(&deck_id)?.pop()
    }

    /// Takes back the deck's newest entry `matches` picks, the gesture undo's reconciliation.
    pub fn take_newest(
        &mut self,
        deck_id: Uuid,
        matches: impl Fn(&UndoAction) -> bool,
    ) -> Option<UndoAction> {
        take_newest_in(self.entries.get_mut(&deck_id)?, matches)
    }

    /// Drops the deck's removals of cards `in_deck` holds again.
    pub fn drop_removals_of(&mut self, deck_id: Uuid, in_deck: &[Uuid]) {
        if let Some(log) = self.entries.get_mut(&deck_id) {
            drop_removals_of(log, in_deck);
        }
    }

    /// Drops the deck's whole log, as an import does.
    pub fn clear(&mut self, deck_id: Uuid) {
        self.entries.remove(&deck_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_removal_s_undo_holds_the_row_at_its_copies() {
        let counterspell = crate::test_support::card("Counterspell");
        let id = counterspell.scryfall_data.id;
        let deck = crate::test_support::deck(
            crate::test_support::deck_profile("Isshin"),
            vec![crate::test_support::card("Island"), counterspell],
        );
        let Some(UndoAction::Removed { entry, baseline }) = UndoAction::removal(&deck.entries, id)
        else {
            panic!("a removal");
        };
        assert_eq!(entry.deck_card.scryfall_data_id, id);
        assert_eq!(baseline, 1);
        assert!(
            UndoAction::removal(&deck.entries, Uuid::nil()).is_none(),
            "a card the deck lacks has nothing to undo"
        );
    }

    fn added(card_id: Uuid, name: &str) -> UndoAction {
        UndoAction::Added {
            card_id,
            card_name: name.to_owned(),
        }
    }

    fn name_of(action: &UndoAction) -> &str {
        match action {
            UndoAction::Added { card_name, .. } => card_name,
            other @ (UndoAction::Removed { .. }
            | UndoAction::QuantityChanged { .. }
            | UndoAction::MovedBoard { .. }
            | UndoAction::MvpToggled { .. }
            | UndoAction::FlagToggled { .. }
            | UndoAction::PrintingChanged { .. }
            | UndoAction::CommandZonePrintingChanged { .. }
            | UndoAction::SentTo { .. }) => panic!("only adds here: {other:?}"),
        }
    }

    #[test]
    fn the_log_drops_its_oldest_past_the_cap() {
        let deck = Uuid::new_v4();
        let mut store = UndoStore::default();
        for i in 0..MAX_UNDO_ACTIONS + 5 {
            store.push(deck, added(Uuid::new_v4(), &i.to_string()));
        }
        let log = store.log(deck);
        assert_eq!(log.len(), MAX_UNDO_ACTIONS);
        assert_eq!(name_of(&log[0]), "5");
        assert_eq!(
            name_of(log.last().unwrap()),
            (MAX_UNDO_ACTIONS + 4).to_string()
        );
    }

    #[test]
    fn take_newest_takes_the_latest_match_and_misses_cleanly() {
        let (deck, card, other) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        let mut store = UndoStore::default();
        store.push(deck, added(card, "first"));
        store.push(deck, added(other, "unrelated"));
        store.push(deck, added(card, "second"));
        let is_card =
            |a: &UndoAction| matches!(a, UndoAction::Added { card_id, .. } if *card_id == card);
        assert_eq!(
            name_of(&store.take_newest(deck, is_card).unwrap()),
            "second"
        );
        assert_eq!(name_of(&store.take_newest(deck, is_card).unwrap()), "first");
        assert!(store.take_newest(deck, is_card).is_none());
        assert_eq!(store.log(deck).len(), 1, "a miss takes nothing");
        assert!(store.take_newest(Uuid::new_v4(), is_card).is_none());
    }

    #[test]
    fn decks_keep_separate_logs_and_pop_newest_first() {
        let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
        let mut store = UndoStore::default();
        store.push(a, added(Uuid::new_v4(), "a1"));
        store.push(a, added(Uuid::new_v4(), "a2"));
        assert!(store.is_empty(b));
        assert_eq!(name_of(&store.pop(a).unwrap()), "a2");
        store.clear(a);
        assert!(store.is_empty(a));
    }

    #[test]
    fn the_main_deck_is_the_servers_default_board() {
        assert_eq!(create_board_field(Board::Deck), None);
        assert_eq!(
            create_board_field(Board::Maybeboard).as_deref(),
            Some("maybeboard")
        );
        assert_eq!(
            create_board_field(Board::Sideboard).as_deref(),
            Some("sideboard")
        );
    }
}
