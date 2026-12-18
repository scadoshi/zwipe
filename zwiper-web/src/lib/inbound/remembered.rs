//! A signal kept in the tab's session, so a card screen's view comes back as it was left, not only on Back.

use dioxus::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::outbound::storage::SessionStorage;
use crate::outbound::view_memory::ViewMemory;
use uuid::Uuid;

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
