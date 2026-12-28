//! What the app keeps above the router for Home's hand.

use uuid::Uuid;
use zwipe_ui::screens::home::HeldHand;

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
