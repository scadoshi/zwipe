//! Per-deck parking for the add screen's search stack.
//!
//! Leaving the add screen parks the live stack under its deck id; returning
//! to that deck with the same filter restores it instead of refetching, so
//! every deck resumes exactly where its swiping left off. Restart loses the
//! cache, but durable skips mean a fresh fetch serves the right cards anyway.

use std::collections::HashMap;

use components::RootModel;
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_ui::screens::add_cards::State;

use crate::inbound::screens::deck::card::components::action_history::AddAction;

/// Most-recently-used decks kept parked; the oldest is evicted beyond this.
/// Matches the server's `MAX_DECKS_PER_USER`, so in practice every deck a user
/// can own stays parked: trimmed parks are small (~80 cards) and the cache
/// only ever holds decks visited this app session.
const MAX_PARKED_DECKS: usize = 20;

/// Swiped-past cards kept when parking: the undo depth after returning.
const PARKED_BEHIND_CARDS: usize = 50;

/// A parked search stack for one deck.
pub(crate) struct ParkedStack {
    /// The card list (behind-cursor zone trimmed on park).
    pub cards: Vec<Card>,
    /// Cursor position within `cards`.
    pub index: usize,
    /// Undo history (trimmed to the kept behind-cursor depth).
    pub history: Vec<AddAction>,
    /// Filter that produced the stack; a change invalidates the park.
    pub filter: CardQueryBuilder,
    /// Whether pagination had already run dry.
    pub exhausted: bool,
}

impl ParkedStack {
    /// Cuts the swiped-past cards to the undo depth.
    fn trim(&mut self) {
        let cut = self.index.saturating_sub(PARKED_BEHIND_CARDS);
        if cut > 0 {
            self.cards.drain(..cut);
            self.index = self.index.min(PARKED_BEHIND_CARDS);
        }
        // History deeper than the kept zone has no card to step back onto.
        let excess = self.history.len().saturating_sub(self.index);
        self.history.drain(..excess);
    }
}

/// App-scoped MRU cache of parked stacks, one per deck.
#[derive(Clone, Copy)]
pub(crate) struct AddStackCache {
    entries: Signal<Vec<(Uuid, ParkedStack)>>,
    /// The model each deck's Add last left, which its writes still out keep alive.
    left: Signal<HashMap<Uuid, RootModel<State>>>,
}

/// Creates the cache (provided as context in `spawn_upkeeper`).
pub(crate) fn use_add_stack_cache() -> AddStackCache {
    AddStackCache {
        entries: use_signal(Vec::new),
        left: use_signal(HashMap::new),
    }
}

impl AddStackCache {
    /// Parks a deck's stack: trims the swiped-past zone to the undo depth,
    /// fronts the deck in the MRU order, and evicts beyond the cap.
    pub(crate) fn park(&mut self, deck_id: Uuid, mut parked: ParkedStack) {
        parked.trim();

        let mut entries = self.entries.write();
        entries.retain(|(id, _)| *id != deck_id);
        entries.insert(0, (deck_id, parked));
        entries.truncate(MAX_PARKED_DECKS);
    }

    /// Replaces a deck's parked stack with `parked`, as a write that answered after the screen
    /// went leaves it. A stack dropped or taken since stays so.
    pub(crate) fn repark(&mut self, deck_id: Uuid, mut parked: ParkedStack) {
        let Ok(mut entries) = self.entries.try_write() else {
            return;
        };
        if let Some((_, kept)) = entries.iter_mut().find(|(id, _)| *id == deck_id) {
            parked.trim();
            *kept = parked;
        }
    }

    /// Remembers the model `deck_id`'s Add leaves, for the next Add to share while writes hold it.
    pub(crate) fn leave(&mut self, deck_id: Uuid, model: RootModel<State>) {
        self.left.write().insert(deck_id, model);
    }

    /// The model `deck_id`'s Add last left; its writes may have let it go since.
    pub(crate) fn left(&self, deck_id: Uuid) -> Option<RootModel<State>> {
        self.left.peek().get(&deck_id).copied()
    }

    /// Drops every parked stack: a setting that shapes the search changed, so each pile is stale.
    pub(crate) fn clear(&mut self) {
        self.entries.write().clear();
    }

    /// Removes and returns a deck's parked stack, if any.
    pub(crate) fn take(&mut self, deck_id: Uuid) -> Option<ParkedStack> {
        let mut entries = self.entries.write();
        let pos = entries.iter().position(|(id, _)| *id == deck_id)?;
        Some(entries.remove(pos).1)
    }
}
