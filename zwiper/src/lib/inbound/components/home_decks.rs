//! The deck list Home last drew, cached above the router.

use uuid::Uuid;
use zwipe_ui::screens::home::RecentDeck;

/// The last deck list fetched, kept above the router (as
/// `Signal<Option<CachedDecks>>`) so a return to Home lists the decks at
/// once while the refetch is out.
#[derive(Debug, Clone, PartialEq)]
pub struct CachedDecks {
    /// The user the decks belong to; another user's copy is never shown.
    pub user_id: Uuid,
    /// The decks, the most recently changed first.
    pub decks: Vec<RecentDeck>,
}
