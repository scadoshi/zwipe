//! Per-(screen, deck) filter memory.
//!
//! Every swipe screen on every deck remembers its own filter for the session:
//! each screen owns a local `Signal<CardQueryBuilder>` (provided as context so
//! the filter modules bind to it), initialized from here on mount and parked
//! back on drop. With one context per screen, a filter cannot leak across
//! screens. In-memory only: an app restart forgets.

use std::collections::HashMap;

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_ui::filter::seeded::Seeded;

/// Which screen a remembered filter belongs to. The add screen's two sources
/// are separate scopes: toggling parks one and restores the other.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum FilterScope {
    /// Deck cards screen (view).
    Cards,
    /// Remove cards screen.
    Remove,
    /// Add screen, Search source.
    AddSearch,
    /// Add screen, Maybeboard source.
    AddMaybeboard,
}

/// App-scoped store of remembered filters, keyed by (scope, deck). Unbounded
/// on purpose: builders are tiny, and the map only holds decks visited this
/// session.
#[derive(Clone, Copy)]
pub(crate) struct FilterStore {
    entries: Signal<HashMap<(FilterScope, Uuid), CardQueryBuilder>>,
    /// What Add had filled into each deck's `AddSearch` filter by itself.
    seeded: Signal<HashMap<Uuid, Seeded>>,
}

/// Creates the store (provided as context in `spawn_upkeeper`).
pub(crate) fn use_filter_store() -> FilterStore {
    FilterStore {
        entries: use_signal(HashMap::new),
        seeded: use_signal(HashMap::new),
    }
}

impl FilterStore {
    /// The filter last parked for this (scope, deck), if any.
    pub(crate) fn restore(&self, scope: FilterScope, deck_id: Uuid) -> Option<CardQueryBuilder> {
        self.entries.peek().get(&(scope, deck_id)).cloned()
    }

    /// Remembers a filter for this (scope, deck), replacing any prior one.
    pub(crate) fn park(&mut self, scope: FilterScope, deck_id: Uuid, filter: CardQueryBuilder) {
        self.entries.write().insert((scope, deck_id), filter);
    }

    /// What Add had filled into this deck's Search filter by itself when the filter was parked.
    pub(crate) fn restore_seeded(&self, deck_id: Uuid) -> Option<Seeded> {
        self.seeded.peek().get(&deck_id).cloned()
    }

    /// Remembers what Add filled into this deck's Search filter by itself, replacing any prior one.
    pub(crate) fn park_seeded(&mut self, deck_id: Uuid, seeded: Seeded) {
        self.seeded.write().insert(deck_id, seeded);
    }
}
