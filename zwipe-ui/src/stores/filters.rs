//! Each card screen's filter per deck, so a filter never leaks from one screen or deck to another.

use std::collections::HashMap;

use uuid::Uuid;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;

use crate::filter::seeded::Seeded;

/// Which screen a remembered filter belongs to. Add's two sources keep separate filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FilterScope {
    /// The deck cards view.
    Cards,
    /// The Remove screen.
    Remove,
    /// Add, swiping search results.
    AddSearch,
    /// Add, swiping the maybeboard.
    AddMaybeboard,
}

/// Remembered filters by screen and deck.
#[derive(Debug, Default)]
pub struct FilterStore {
    entries: HashMap<(FilterScope, Uuid), CardQueryBuilder>,
    /// What Add had filled into each deck's [`FilterScope::AddSearch`] filter by itself.
    seeded: HashMap<Uuid, Seeded>,
}

impl FilterStore {
    /// The filter last parked for this screen and deck.
    #[must_use]
    pub fn restore(&self, scope: FilterScope, deck_id: Uuid) -> Option<CardQueryBuilder> {
        self.entries.get(&(scope, deck_id)).cloned()
    }

    /// Every remembered filter with its screen and deck, in no set order.
    pub fn entries(&self) -> impl Iterator<Item = (FilterScope, Uuid, &CardQueryBuilder)> {
        self.entries
            .iter()
            .map(|((scope, deck_id), filter)| (*scope, *deck_id, filter))
    }

    /// Remembers a filter, replacing the one before.
    pub fn park(&mut self, scope: FilterScope, deck_id: Uuid, filter: CardQueryBuilder) {
        self.entries.insert((scope, deck_id), filter);
    }

    /// What Add had filled into this deck's Search filter by itself when the filter was parked.
    #[must_use]
    pub fn restore_seeded(&self, deck_id: Uuid) -> Option<Seeded> {
        self.seeded.get(&deck_id).cloned()
    }

    /// Every deck's [`restore_seeded`](Self::restore_seeded) with the deck, in no set order.
    pub fn all_seeded(&self) -> impl Iterator<Item = (Uuid, &Seeded)> {
        self.seeded
            .iter()
            .map(|(deck_id, seeded)| (*deck_id, seeded))
    }

    /// Remembers what Add filled into this deck's Search filter by itself, replacing the one before.
    pub fn park_seeded(&mut self, deck_id: Uuid, seeded: Seeded) {
        self.seeded.insert(deck_id, seeded);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_stay_with_their_screen_and_deck() {
        let (deck, other) = (Uuid::new_v4(), Uuid::new_v4());
        let mut store = FilterStore::default();
        store.park(
            FilterScope::Cards,
            deck,
            CardQueryBuilder::with_name_contains("bolt"),
        );
        assert_eq!(
            store
                .restore(FilterScope::Cards, deck)
                .unwrap()
                .name_contains(),
            Some("bolt")
        );
        assert!(store.restore(FilterScope::Remove, deck).is_none());
        assert!(store.restore(FilterScope::Cards, other).is_none());
        store.park(FilterScope::Cards, deck, CardQueryBuilder::default());
        assert!(store.restore(FilterScope::Cards, deck).unwrap().is_empty());
    }
}
