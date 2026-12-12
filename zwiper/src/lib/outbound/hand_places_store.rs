//! The places of the hand Home last dealt, kept across launches so the next
//! launch's loading hand stands for that hand instead of a full one.
//!
//! Same backends as [`count_scope_store`]: the keyring on Apple and desktop,
//! a file in Android private storage. Never deleted on logout; the value
//! names its user, and another user's is not read.
//!
//! [`count_scope_store`]: crate::outbound::count_scope_store

use uuid::Uuid;
use zwipe_ui::screens::home::{places_from_line, places_line};

use crate::outbound::device_store;

/// Saves `places` for `user`, signed out when `None`, logging errors instead
/// of returning them.
pub fn infallible_save(user: Option<Uuid>, places: &[usize]) {
    if let Err(e) = device_store::save(KEY, places_line(user, places).as_bytes()) {
        tracing::error!("failed to save the hand's places: {e}");
    }
}

/// The places saved for `user`, or none when nothing is saved, another
/// user's are, or they cannot be read.
pub fn restored(user: Option<Uuid>) -> Option<Vec<usize>> {
    match device_store::load(KEY) {
        Ok(bytes) => bytes.and_then(|b| from_stored(&b, user)),
        Err(e) => {
            tracing::error!("failed to load the hand's places: {e}");
            None
        }
    }
}

/// Reads the stored form; anything unreadable is nothing.
fn from_stored(bytes: &[u8], user: Option<Uuid>) -> Option<Vec<usize>> {
    std::str::from_utf8(bytes)
        .ok()
        .and_then(|line| places_from_line(line, user))
}

/// Where the places are kept.
const KEY: device_store::Key = device_store::Key {
    keyring: concat!(env!("CARGO_PKG_NAME"), "-hand-places"),
    file: "hand_places",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_read_back_as_they_were_stored_for_their_user() {
        let user = Some(Uuid::from_u128(7));
        let stored = places_line(user, &[8, 3, 10]);
        assert_eq!(from_stored(stored.as_bytes(), user), Some(vec![8, 3, 10]));
        assert_eq!(from_stored(stored.as_bytes(), None), None);
    }

    #[test]
    fn unreadable_stored_places_are_nothing() {
        assert_eq!(from_stored(b"???", None), None);
        assert_eq!(from_stored(&[0xff, 0xfe], None), None);
    }
}
