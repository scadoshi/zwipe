//! The nightly set sync's checks and counts.

/// The fewest sets a whole Scryfall set list holds: it lists over a thousand, so a shorter list
/// is a broken answer, and syncing it would delete most of the catalog.
pub const MIN_WHOLE_SET_LIST: usize = 500;

/// What a set sync wrote.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SetSyncCounts {
    /// Sets inserted or updated from the list.
    pub upserted: u64,
    /// Sets deleted because the list no longer names them.
    pub deleted: u64,
    /// Sets whose card count changed.
    pub recounted: u64,
}

/// Refuses a set list of `len` sets that is too short to be whole.
///
/// # Errors
///
/// Fails when `len` is under [`MIN_WHOLE_SET_LIST`].
pub fn check_whole(len: usize) -> anyhow::Result<()> {
    if len < MIN_WHOLE_SET_LIST {
        anyhow::bail!(
            "Scryfall's set list held {len} sets, under the {MIN_WHOLE_SET_LIST} a whole list has"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_refuses_a_short_list_and_takes_a_whole_one() {
        assert!(check_whole(0).is_err());
        assert!(check_whole(MIN_WHOLE_SET_LIST - 1).is_err());
        assert!(check_whole(MIN_WHOLE_SET_LIST).is_ok());
    }
}
