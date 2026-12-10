//! What the app keeps above the router for Home's decks and hand.

use uuid::Uuid;
use zwipe_core::domain::deck::deck_profile::DeckProfile;
use zwipe_ui::screens::home::HeldHand;

/// The last deck list fetched, kept above the router (as
/// `Signal<Option<CachedDecks>>`) so a return to Home lists the decks at
/// once while the refetch is out.
#[derive(Debug, Clone, PartialEq)]
pub struct CachedDecks {
    /// The user the decks belong to; another user's copy is never shown.
    pub user_id: Uuid,
    /// What zerver answered.
    pub decks: Vec<DeckProfile>,
}

/// The hand Home last dealt, kept above the router (as
/// `Signal<Option<CachedHand>>`) so a return to Home fans it at once while
/// its cards are fetched again.
#[derive(Debug, Clone, PartialEq)]
pub struct CachedHand {
    /// The user the hand belongs to; another user's copy is never shown.
    pub user_id: Uuid,
    /// The hand's cards.
    pub hand: HeldHand,
}
