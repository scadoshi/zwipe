//! A signal kept in the tab's session, so a card screen's view comes back as it was left, not only on Back.

use dioxus::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;
use uuid::Uuid;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;

use crate::outbound::storage::SessionStorage;
use crate::outbound::view_memory::ViewMemory;

/// The slot for `screen` on deck `deck_id`.
pub(crate) fn deck_slot(screen: &str, deck_id: Uuid) -> String {
    ViewMemory::<SessionStorage>::slot(screen, Some(deck_id))
}

/// A signal for `slot` ([`ViewMemory::slot`]), starting from the value saved under it in this tab, else from `init`, and saved
/// again each time it changes. `to_wire` and `from_wire` turn the value into what is saved and back, `None` when a saved value no
/// longer reads. `slot` is read once, at mount, so a deck's screen remembers under that deck.
pub(crate) fn use_remembered<T, W>(
    slot: String,
    init: impl FnOnce() -> T,
    to_wire: fn(&T) -> W,
    from_wire: fn(W) -> Option<T>,
) -> Signal<T>
where
    T: Clone + 'static,
    W: Serialize + DeserializeOwned + 'static,
{
    let saved = slot.clone();
    let value = use_signal(move || {
        ViewMemory::browser()
            .load::<W>(&saved)
            .and_then(from_wire)
            .unwrap_or_else(init)
    });
    use_effect(move || {
        let wire = to_wire(&value.read());
        ViewMemory::browser().save(&slot, &wire);
    });
    value
}

/// The slot the Budget currency pick is kept under for deck `deck_id`.
pub(crate) fn budget_slot(deck_id: Uuid) -> String {
    deck_slot("deck budget", deck_id)
}

/// The currency Budget opens on from `slot`: the pick saved there this session, else `own`, the deck's own currency.
pub(crate) fn budget_opening(slot: &str, own: PriceCurrency) -> PriceCurrency {
    kept_budget_pick(slot).unwrap_or(own)
}

/// The Budget pick saved under `slot` this session, if any.
pub(crate) fn kept_budget_pick(slot: &str) -> Option<PriceCurrency> {
    ViewMemory::browser().load(slot)
}

/// The slot the Budget currency pick is kept under for the shared deck its link's `token` names.
pub(crate) fn shared_budget_slot(token: Uuid) -> String {
    deck_slot("shared budget", token)
}

/// Keeps `picked` under `slot` once it differs from `opened`, the currency Budget opened on, or a pick is already kept there.
/// Until someone picks, nothing is saved, so a later change to the deck's own currency still leads.
pub(crate) fn keep_budget_pick(slot: &str, opened: PriceCurrency, picked: PriceCurrency) {
    let memory = ViewMemory::browser();
    if picked != opened || memory.load::<PriceCurrency>(slot).is_some() {
        memory.save(slot, &picked);
    }
}
