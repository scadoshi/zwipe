//! The deck cards screen's List | Stacks choice, kept across launches.
//!
//! Same backends as [`count_scope_store`]: the keyring on Apple and desktop,
//! a file in Android private storage. Never deleted on logout; it is a
//! display choice, not account data.
//!
//! [`count_scope_store`]: crate::outbound::count_scope_store

use zwipe_ui::deck_cards::stacks::CardsView;

use crate::outbound::device_store;

/// Saves `view`, logging errors instead of returning them.
pub fn infallible_save(view: CardsView) {
    if let Err(e) = device_store::save(KEY, view.key().as_bytes()) {
        tracing::error!("failed to save the cards view: {e}");
    }
}

/// The saved view, or the List when none is saved or it cannot be read.
pub fn restored() -> CardsView {
    match device_store::load(KEY) {
        Ok(bytes) => bytes.map_or(CardsView::List, |b| from_stored(&b)),
        Err(e) => {
            tracing::error!("failed to load the cards view: {e}");
            CardsView::List
        }
    }
}

/// Reads the stored form; anything unreadable is the List.
fn from_stored(bytes: &[u8]) -> CardsView {
    std::str::from_utf8(bytes)
        .ok()
        .and_then(CardsView::from_key)
        .unwrap_or(CardsView::List)
}

/// Where the view is kept.
const KEY: device_store::Key = device_store::Key {
    keyring: concat!(env!("CARGO_PKG_NAME"), "-cards-view"),
    file: "cards_view",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_reads_back_as_it_was_stored() {
        for view in [CardsView::List, CardsView::Stacks] {
            assert_eq!(from_stored(view.key().as_bytes()), view);
        }
    }

    #[test]
    fn an_unreadable_stored_view_is_the_list() {
        assert_eq!(from_stored(b"???"), CardsView::List);
        assert_eq!(from_stored(&[0xff, 0xfe]), CardsView::List);
    }
}
