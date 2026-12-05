//! The commander maybeboard's sort, kept across launches.
//!
//! Same backends as [`count_scope_store`]: the keyring on Apple and desktop,
//! a file in Android private storage. Never deleted on logout; it is a
//! display choice, not account data.
//!
//! [`count_scope_store`]: crate::outbound::count_scope_store

use zwipe_ui::commander::maybeboard::Sort;

use crate::outbound::device_store;

/// Saves `sort`, logging errors instead of returning them.
pub fn infallible_save(sort: Sort) {
    if let Err(e) = device_store::save(KEY, sort.key().as_bytes()) {
        tracing::error!("failed to save the maybeboard sort: {e}");
    }
}

/// The saved sort, or the default (Newest saved) when none is saved or it
/// cannot be read.
pub fn restored() -> Sort {
    match device_store::load(KEY) {
        Ok(bytes) => bytes.map_or_else(Sort::default, |b| from_stored(&b)),
        Err(e) => {
            tracing::error!("failed to load the maybeboard sort: {e}");
            Sort::default()
        }
    }
}

/// Reads the stored form; anything unreadable is the default.
fn from_stored(bytes: &[u8]) -> Sort {
    std::str::from_utf8(bytes)
        .ok()
        .and_then(Sort::from_key)
        .unwrap_or_default()
}

/// Where the sort is kept.
const KEY: device_store::Key = device_store::Key {
    keyring: concat!(env!("CARGO_PKG_NAME"), "-maybeboard-sort"),
    file: "maybeboard_sort",
};

#[cfg(test)]
mod tests {
    use zwipe_core::domain::card::search_card::card_filter::sort_direction::SortDirection;
    use zwipe_ui::commander::maybeboard::SortBy;

    use super::*;

    #[test]
    fn a_sort_reads_back_as_it_was_stored() {
        let sort = Sort {
            by: SortBy::Color,
            direction: SortDirection::Descending,
        };
        assert_eq!(from_stored(sort.key().as_bytes()), sort);
    }

    #[test]
    fn an_unreadable_stored_sort_is_the_default() {
        assert_eq!(from_stored(b"???"), Sort::default());
        assert_eq!(from_stored(&[0xff, 0xfe]), Sort::default());
    }
}
