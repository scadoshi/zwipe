//! The places of the hand Home last dealt, the sections it had, how many
//! rows its Recent decks stood and their shapes, and whether its week had a
//! swipe, kept in browser storage so the next visit loads in the shape it will
//! settle in.

use uuid::Uuid;
use zwipe_ui::screens::home::{
    DeckShape, KeptSections, KeptWeek, deck_rows_from_line, deck_rows_line, deck_shapes_from_line,
    deck_shapes_line, places_from_line, places_line,
};

use crate::outbound::storage::{BrowserStorage, Storage};

/// The storage key the places live under.
const KEY: &str = "zwiper-web.hand-places";

/// The storage key the sections live under.
const SECTIONS_KEY: &str = "zwiper-web.home-sections";

/// The storage key the count of Recent decks' rows lives under.
const DECK_ROWS_KEY: &str = "zwiper-web.home-deck-rows";

/// The storage key the shapes of Recent decks' rows live under.
const DECK_SHAPES_KEY: &str = "zwiper-web.home-deck-shapes";

/// The storage key whether the week had a swipe lives under.
const WEEK_KEY: &str = "zwiper-web.home-week";

/// Saves and loads the last dealt hand's places, in `S`.
#[derive(Debug, Clone, Default)]
pub struct HandPlacesStore<S> {
    storage: S,
}

impl HandPlacesStore<BrowserStorage> {
    /// The store over the browser's `localStorage`.
    pub fn browser() -> Self {
        Self::new(BrowserStorage)
    }
}

impl<S: Storage> HandPlacesStore<S> {
    /// A store over `storage`.
    pub fn new(storage: S) -> Self {
        Self { storage }
    }

    /// The places last saved for `user`, signed out when `None`; none when
    /// nothing was saved, another user's were, or the value is unreadable.
    pub fn load(&self, user: Option<Uuid>) -> Option<Vec<usize>> {
        self.storage
            .read(KEY)
            .and_then(|line| places_from_line(&line, user))
    }

    /// Stores `places` for `user`, logging a failure; a lost write only
    /// means the next visit's loading hand stands for a full one.
    pub fn save(&self, user: Option<Uuid>, places: &[usize]) {
        if let Err(e) = self.storage.write(KEY, &places_line(user, places)) {
            tracing::debug!("hand places not saved: {e}");
        }
    }

    /// The sections last saved for `user`; none when nothing was saved,
    /// another user's were, or the value is unreadable.
    pub fn load_sections(&self, user: Uuid) -> Option<KeptSections> {
        self.storage
            .read(SECTIONS_KEY)
            .and_then(|line| KeptSections::from_line(&line, user))
    }

    /// Stores `sections` for `user`, logging a failure; a lost write only
    /// means the next visit's hand waits for the counts.
    pub fn save_sections(&self, user: Uuid, sections: KeptSections) {
        if let Err(e) = self.storage.write(SECTIONS_KEY, &sections.line(user)) {
            tracing::debug!("home sections not saved: {e}");
        }
    }

    /// How many rows `user`'s Recent decks last stood; none when nothing was
    /// saved, another user's was, or the value is unreadable.
    pub fn load_deck_rows(&self, user: Uuid) -> Option<usize> {
        self.storage
            .read(DECK_ROWS_KEY)
            .and_then(|line| deck_rows_from_line(&line, user))
    }

    /// Stores `rows` for `user`, logging a failure; a lost write only means
    /// the next visit's Recent decks loads as a full one.
    pub fn save_deck_rows(&self, user: Uuid, rows: usize) {
        if let Err(e) = self
            .storage
            .write(DECK_ROWS_KEY, &deck_rows_line(user, rows))
        {
            tracing::debug!("recent decks' rows not saved: {e}");
        }
    }

    /// The shapes of the rows `user`'s Recent decks last stood; none when
    /// nothing was saved, another user's were, or the value is unreadable.
    pub fn load_deck_shapes(&self, user: Uuid) -> Option<Vec<DeckShape>> {
        self.storage
            .read(DECK_SHAPES_KEY)
            .and_then(|line| deck_shapes_from_line(&line, user))
    }

    /// Stores `shapes` for `user`, logging a failure; a lost write only means
    /// the next visit's Recent decks loads as typical rows.
    pub fn save_deck_shapes(&self, user: Uuid, shapes: &[DeckShape]) {
        if let Err(e) = self
            .storage
            .write(DECK_SHAPES_KEY, &deck_shapes_line(user, shapes))
        {
            tracing::debug!("recent decks' shapes not saved: {e}");
        }
    }

    /// Whether `user`'s week last had a swipe; none when nothing was saved,
    /// another user's was, or the value is unreadable.
    pub fn load_week(&self, user: Uuid) -> Option<KeptWeek> {
        self.storage
            .read(WEEK_KEY)
            .and_then(|line| KeptWeek::from_line(&line, user))
    }

    /// Stores `week` for `user`, logging a failure; a lost write only means
    /// the next visit's week loads as one with a swipe.
    pub fn save_week(&self, user: Uuid, week: KeptWeek) {
        if let Err(e) = self.storage.write(WEEK_KEY, &week.line(user)) {
            tracing::debug!("the week not saved: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outbound::storage::MemoryStorage;

    #[test]
    fn saved_places_load_back_for_their_user_only() {
        let store = HandPlacesStore::new(MemoryStorage::default());
        let user = Some(Uuid::from_u128(7));
        assert_eq!(store.load(user), None);
        store.save(user, &[8, 3, 10]);
        assert_eq!(store.load(user), Some(vec![8, 3, 10]));
        assert_eq!(store.load(None), None);
        assert_eq!(store.load(Some(Uuid::from_u128(8))), None);
    }

    #[test]
    fn saved_sections_load_back_for_their_user_only() {
        let store = HandPlacesStore::new(MemoryStorage::default());
        let user = Uuid::from_u128(7);
        let kept = KeptSections::All;
        assert_eq!(store.load_sections(user), None);
        store.save_sections(user, kept);
        assert_eq!(store.load_sections(user), Some(kept));
        assert_eq!(store.load_sections(Uuid::from_u128(8)), None);
    }

    #[test]
    fn saved_deck_rows_load_back_for_their_user_beside_the_sections() {
        let store = HandPlacesStore::new(MemoryStorage::default());
        let user = Uuid::from_u128(7);
        store.save_sections(user, KeptSections::All);
        assert_eq!(store.load_deck_rows(user), None, "a store from before them");
        store.save_deck_rows(user, 1);
        assert_eq!(store.load_deck_rows(user), Some(1));
        assert_eq!(store.load_sections(user), Some(KeptSections::All));
        assert_eq!(store.load_deck_rows(Uuid::from_u128(8)), None);
    }

    #[test]
    fn saved_deck_shapes_load_back_for_their_user_beside_the_count() {
        let store = HandPlacesStore::new(MemoryStorage::default());
        let user = Uuid::from_u128(7);
        store.save_deck_rows(user, 1);
        assert_eq!(store.load_deck_shapes(user), None, "from before them");
        let shapes = deck_shapes_from_line(&format!("{user}|1,2,3.8,f9z22o12p6"), user).unwrap();
        store.save_deck_shapes(user, &shapes);
        assert_eq!(store.load_deck_shapes(user), Some(shapes));
        assert_eq!(store.load_deck_rows(user), Some(1));
        assert_eq!(store.load_deck_shapes(Uuid::from_u128(8)), None);
    }
    #[test]
    fn a_saved_week_loads_back_for_its_user_only() {
        let store = HandPlacesStore::new(MemoryStorage::default());
        let user = Uuid::from_u128(7);
        assert_eq!(store.load_week(user), None);
        let week = KeptWeek::from_line(&format!("{user}|2026-12-21|none"), user).unwrap();
        store.save_week(user, week);
        assert_eq!(store.load_week(user), Some(week));
        assert_eq!(store.load_week(Uuid::from_u128(8)), None);
    }
}
