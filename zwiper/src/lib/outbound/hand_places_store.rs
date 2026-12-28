//! The places of the hand Home last dealt, the sections it had, how many
//! rows its Recent decks stood and their shapes, and whether its week had a
//! swipe, kept across launches so the next launch loads in the shape it will
//! settle in.
//!
//! Same backends as [`count_scope_store`]: the keyring on Apple and desktop,
//! a file in Android private storage. Never deleted on logout; the value
//! names its user, and another user's is not read.
//!
//! [`count_scope_store`]: crate::outbound::count_scope_store

use uuid::Uuid;
use zwipe_ui::screens::home::{
    DeckShape, KeptSections, KeptWeek, deck_rows_from_line, deck_rows_line, deck_shapes_from_line,
    deck_shapes_line, places_from_line, places_line,
};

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

/// Saves `rows` for `user`, logging errors instead of returning them.
pub fn infallible_save_deck_rows(user: Uuid, rows: usize) {
    if let Err(e) = device_store::save(DECK_ROWS_KEY, deck_rows_line(user, rows).as_bytes()) {
        tracing::error!("failed to save Recent decks' rows: {e}");
    }
}

/// How many rows `user`'s Recent decks last stood, or none when nothing is
/// saved, another user's is, or it cannot be read.
pub fn restored_deck_rows(user: Uuid) -> Option<usize> {
    match device_store::load(DECK_ROWS_KEY) {
        Ok(bytes) => bytes.and_then(|b| deck_rows_from_stored(&b, user)),
        Err(e) => {
            tracing::error!("failed to load Recent decks' rows: {e}");
            None
        }
    }
}

/// Saves `shapes` for `user`, logging errors instead of returning them.
pub fn infallible_save_deck_shapes(user: Uuid, shapes: &[DeckShape]) {
    if let Err(e) = device_store::save(DECK_SHAPES_KEY, deck_shapes_line(user, shapes).as_bytes()) {
        tracing::error!("failed to save Recent decks' shapes: {e}");
    }
}

/// The shapes of the rows `user`'s Recent decks last stood, or none when
/// nothing is saved, another user's are, or they cannot be read.
pub fn restored_deck_shapes(user: Uuid) -> Option<Vec<DeckShape>> {
    match device_store::load(DECK_SHAPES_KEY) {
        Ok(bytes) => bytes.and_then(|b| deck_shapes_from_stored(&b, user)),
        Err(e) => {
            tracing::error!("failed to load Recent decks' shapes: {e}");
            None
        }
    }
}

/// Saves `week` for `user`, logging errors instead of returning them.
pub fn infallible_save_week(user: Uuid, week: KeptWeek) {
    if let Err(e) = device_store::save(WEEK_KEY, week.line(user).as_bytes()) {
        tracing::error!("failed to save whether the week had a swipe: {e}");
    }
}

/// Whether `user`'s week last had a swipe, or none when nothing is saved,
/// another user's is, or it cannot be read.
pub fn restored_week(user: Uuid) -> Option<KeptWeek> {
    match device_store::load(WEEK_KEY) {
        Ok(bytes) => bytes.and_then(|b| week_from_stored(&b, user)),
        Err(e) => {
            tracing::error!("failed to load whether the week had a swipe: {e}");
            None
        }
    }
}

/// Reads the week's stored form; anything unreadable is nothing.
fn week_from_stored(bytes: &[u8], user: Uuid) -> Option<KeptWeek> {
    std::str::from_utf8(bytes)
        .ok()
        .and_then(|line| KeptWeek::from_line(line, user))
}

/// Reads the shapes' stored form; anything unreadable is nothing.
fn deck_shapes_from_stored(bytes: &[u8], user: Uuid) -> Option<Vec<DeckShape>> {
    std::str::from_utf8(bytes)
        .ok()
        .and_then(|line| deck_shapes_from_line(line, user))
}

/// Reads the stored count of rows; anything unreadable is nothing.
fn deck_rows_from_stored(bytes: &[u8], user: Uuid) -> Option<usize> {
    std::str::from_utf8(bytes)
        .ok()
        .and_then(|line| deck_rows_from_line(line, user))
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

/// Where the count of Recent decks' rows is kept.
const DECK_ROWS_KEY: device_store::Key = device_store::Key {
    keyring: concat!(env!("CARGO_PKG_NAME"), "-home-deck-rows"),
    file: "home_deck_rows",
};

/// Where the shapes of Recent decks' rows are kept.
const DECK_SHAPES_KEY: device_store::Key = device_store::Key {
    keyring: concat!(env!("CARGO_PKG_NAME"), "-home-deck-shapes"),
    file: "home_deck_shapes",
};

/// Where whether the week had a swipe is kept.
const WEEK_KEY: device_store::Key = device_store::Key {
    keyring: concat!(env!("CARGO_PKG_NAME"), "-home-week"),
    file: "home_week",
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
        let kept = KeptSections::All;
        let stored = kept.line(user);
        assert_eq!(sections_from_stored(stored.as_bytes(), user), Some(kept));
        assert_eq!(
            sections_from_stored(stored.as_bytes(), Uuid::from_u128(8)),
            None
        );
        assert_eq!(sections_from_stored(&[0xff, 0xfe], user), None);
    }

    #[test]
    fn deck_rows_read_back_as_they_were_stored_for_their_user() {
        let user = Uuid::from_u128(7);
        let stored = deck_rows_line(user, 2);
        assert_eq!(deck_rows_from_stored(stored.as_bytes(), user), Some(2));
        assert_eq!(
            deck_rows_from_stored(stored.as_bytes(), Uuid::from_u128(8)),
            None
        );
        assert_eq!(deck_rows_from_stored(&[0xff, 0xfe], user), None);
    }

    #[test]
    fn deck_shapes_read_back_as_they_were_stored_for_their_user() {
        let user = Uuid::from_u128(7);
        let shapes = deck_shapes_from_line(&format!("{user}|1,2,3.8,f9z22o12p6"), user).unwrap();
        let stored = deck_shapes_line(user, &shapes);
        assert_eq!(
            deck_shapes_from_stored(stored.as_bytes(), user),
            Some(shapes)
        );
        assert_eq!(deck_shapes_from_stored(&[0xff, 0xfe], user), None);
    }

    #[test]
    fn a_week_reads_back_as_it_was_stored_for_its_user() {
        let user = Uuid::from_u128(7);
        let week = KeptWeek::from_line(&format!("{user}|2026-12-21|swiped"), user).unwrap();
        assert_eq!(
            week_from_stored(week.line(user).as_bytes(), user),
            Some(week)
        );
        assert_eq!(week_from_stored(&[0xff, 0xfe], user), None);
    }

    #[test]
    fn unreadable_stored_places_are_nothing() {
        assert_eq!(from_stored(b"???", None), None);
        assert_eq!(from_stored(&[0xff, 0xfe], None), None);
    }
}
