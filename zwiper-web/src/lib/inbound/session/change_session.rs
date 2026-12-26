//! The one step a screen changes the session through: the browser's copy and the one in memory
//! together.

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::auth::models::session::Session;

use crate::outbound::session_store::SessionStore;
use crate::outbound::storage::Storage;

/// Applies `change` to the stored session and to the one in memory, so a reload starts from what
/// was on screen. Does nothing when signed out. Reads the session without subscribing the caller.
pub fn change_session(mut session: Signal<Option<Session>>, change: impl Fn(&mut Session)) {
    let latest = session.peek().clone();
    if let Some(mut latest) = latest {
        change_stored(&SessionStore::browser(), latest.user.id, &change);
        change(&mut latest);
        session.set(Some(latest));
    }
}

/// Applies `change` to the session in `store` while it is still `user_id`'s.
///
/// The stored copy is changed in place, never replaced by this tab's: another tab may have
/// refreshed it, signed out or signed in as someone else, so it keeps its own token expiry, stays
/// deleted or stays theirs.
fn change_stored<S: Storage>(
    store: &SessionStore<S>,
    user_id: Uuid,
    change: impl Fn(&mut Session),
) {
    let stored = store.infallible_load();
    if let Some(mut stored) = stored.filter(|stored| stored.user.id == user_id) {
        change(&mut stored);
        store.infallible_save(&stored);
    }
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, Duration};

    use super::*;
    use crate::outbound::storage::MemoryStorage;
    use crate::test_fixtures;

    fn store() -> SessionStore<MemoryStorage> {
        SessionStore::new(MemoryStorage::default())
    }

    fn date_pending(session: &mut Session) {
        session.user.pending_email_expires_at = Some(DateTime::UNIX_EPOCH);
    }

    #[test]
    fn the_stored_session_takes_the_change_and_keeps_its_own_expiry() {
        let store = store();
        let mut refreshed = test_fixtures::session();
        refreshed.refresh_token.expires_at += Duration::days(1);
        store.save(&refreshed).unwrap();
        change_stored(&store, refreshed.user.id, date_pending);
        let kept = store.load().unwrap().unwrap();
        assert_eq!(
            kept.user.pending_email_expires_at,
            Some(DateTime::UNIX_EPOCH)
        );
        assert_eq!(
            kept.refresh_token.expires_at,
            refreshed.refresh_token.expires_at
        );
    }

    #[test]
    fn a_session_signed_out_in_another_tab_stays_deleted() {
        let store = store();
        change_stored(&store, test_fixtures::session().user.id, date_pending);
        assert_eq!(store.load().unwrap(), None);
    }

    #[test]
    fn another_accounts_session_is_left_alone() {
        let store = store();
        store.save(&test_fixtures::session()).unwrap();
        let before = store.load().unwrap();
        change_stored(&store, Uuid::max(), date_pending);
        assert_eq!(store.load().unwrap(), before);
    }
}
