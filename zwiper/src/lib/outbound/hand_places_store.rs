//! The places of the hand Home last dealt and the sections it had, kept across
//! launches so the next launch's loading hand stands for that hand instead of
//! a full one, where it will stay.
//!
//! Same backends as [`count_scope_store`]: the keyring on Apple and desktop,
//! a file in Android private storage. Never deleted on logout; the value
//! names its user, and another user's is not read.
//!
//! [`count_scope_store`]: crate::outbound::count_scope_store

use uuid::Uuid;
use zwipe_ui::screens::home::{KeptSections, places_from_line, places_line};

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

/// Saves `sections` for `user`, logging errors instead of returning them.
pub fn infallible_save_sections(user: Uuid, sections: KeptSections) {
    if let Err(e) = device_store::save(SECTIONS_KEY, sections.line(user).as_bytes()) {
        tracing::error!("failed to save Home's sections: {e}");
    }
}

/// The sections saved for `user`, or none when nothing is saved, another
/// user's are, or they cannot be read.
pub fn restored_sections(user: Uuid) -> Option<KeptSections> {
    match device_store::load(SECTIONS_KEY) {
        Ok(bytes) => bytes.and_then(|b| sections_from_stored(&b, user)),
        Err(e) => {
            tracing::error!("failed to load Home's sections: {e}");
            None
        }
    }
}

/// Reads the sections' stored form; anything unreadable is nothing.
fn sections_from_stored(bytes: &[u8], user: Uuid) -> Option<KeptSections> {
    std::str::from_utf8(bytes)
        .ok()
        .and_then(|line| KeptSections::from_line(line, user))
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

/// Where the sections are kept.
const SECTIONS_KEY: device_store::Key = device_store::Key {
    keyring: concat!(env!("CARGO_PKG_NAME"), "-home-sections"),
    file: "home_sections",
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
    fn sections_read_back_as_they_were_stored_for_their_user() {
        let user = Uuid::from_u128(7);
        let kept = KeptSections { play_style: true };
        let stored = kept.line(user);
        assert_eq!(sections_from_stored(stored.as_bytes(), user), Some(kept));
        assert_eq!(
            sections_from_stored(stored.as_bytes(), Uuid::from_u128(8)),
            None
        );
        assert_eq!(sections_from_stored(&[0xff, 0xfe], user), None);
    }

    #[test]
    fn unreadable_stored_places_are_nothing() {
        assert_eq!(from_stored(b"???", None), None);
        assert_eq!(from_stored(&[0xff, 0xfe], None), None);
    }
}
