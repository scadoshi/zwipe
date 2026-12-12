//! The places of the hand Home last dealt, kept in browser storage so the
//! next visit's loading hand stands for that hand instead of a full one.

use uuid::Uuid;
use zwipe_ui::screens::home::{places_from_line, places_line};

use crate::outbound::storage::{BrowserStorage, Storage};

/// The storage key the places live under.
const KEY: &str = "zwiper-web.hand-places";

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
}
