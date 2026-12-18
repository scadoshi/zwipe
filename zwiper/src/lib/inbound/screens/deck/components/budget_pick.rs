//! The Budget currency picked on each deck, kept for the session, so the deck's Profile and its Cards screen price in the same
//! currency and a return to the deck opens on the pick. In memory only: an app restart forgets, as the filters do.

use std::collections::HashMap;

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;

/// App-scoped store of the Budget picks, one per deck picked on this session.
#[derive(Clone, Copy)]
pub(crate) struct BudgetPicks {
    picks: Signal<HashMap<Uuid, PriceCurrency>>,
}

/// Creates the store (provided as context in `spawn_upkeeper`).
pub(crate) fn use_budget_picks() -> BudgetPicks {
    BudgetPicks {
        picks: use_signal(HashMap::new),
    }
}

impl BudgetPicks {
    /// The currency picked on `deck_id` this session, if any. Reading it subscribes the caller.
    pub(crate) fn pick(&self, deck_id: Uuid) -> Option<PriceCurrency> {
        self.picks.read().get(&deck_id).copied()
    }

    /// Keeps `currency` as the pick on `deck_id`.
    pub(crate) fn keep(&mut self, deck_id: Uuid, currency: PriceCurrency) {
        if self.picks.peek().get(&deck_id) != Some(&currency) {
            self.picks.write().insert(deck_id, currency);
        }
    }
}
