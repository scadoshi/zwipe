//! Add card to deck operation.
//!
//! Re-exported from `zwipe_core`. Service-layer error type remains here.

use thiserror::Error;

use crate::domain::deck::models::deck::get_deck_profile::GetDeckProfileError;

/// Errors that can occur during deck card creation execution.
#[derive(Debug, Error)]
pub enum CreateDeckCardError {
    /// Card already exists in this deck (use update to change quantity).
    #[error("card and deck combination already exists")]
    Duplicate,
    /// The printing doesn't exist or has no oracle id, so it can't be a deck card.
    #[error("card not found")]
    UnknownCard,
    /// Cannot add the deck's commander as a regular card.
    #[error("card is this deck's commander")]
    IsCommander,
    /// The finish asked for is one the printing isn't sold in.
    #[error("this printing doesn't come in that finish")]
    FinishNotSold,
    /// Deck has reached the maximum number of cards (verified user, true cap).
    #[error("card limit reached (mainboard, maybeboard, and sideboard all count toward it)")]
    LimitReached,
    /// Deck has reached the unverified card limit.
    #[error("card limit reached across all boards, verify your email to unlock more")]
    UnverifiedLimitReached,
    /// Database returned invalid data after creation.
    #[error("deck card created but database returned invalid object {0}")]
    DeckCardFromDb(anyhow::Error),
    /// Database operation failed.
    #[error(transparent)]
    Database(anyhow::Error),
    /// Error retrieving deck for authorization check.
    #[error(transparent)]
    GetDeckProfileError(#[from] GetDeckProfileError),
    /// Requesting user doesn't own this deck.
    #[error("deck does not belong to requesting user")]
    Forbidden,
}
