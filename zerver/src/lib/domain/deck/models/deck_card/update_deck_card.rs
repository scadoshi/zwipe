//! Update deck card quantity operation.
//!
//! Re-exported from `zwipe_core`. Service-layer error type remains here.

use thiserror::Error;

use crate::domain::deck::models::deck::get_deck_profile::GetDeckProfileError;

/// Errors that can occur during deck card update execution.
#[derive(Debug, Error)]
pub enum UpdateDeckCardError {
    /// Card doesn't exist in this deck (use create to add new cards).
    #[error("deck card not found")]
    NotFound,
    /// Delta would result in quantity ≤ 0 (use delete to remove card entirely).
    #[error("resulting quantity cannot be zero or less")]
    QuantityUnderflow,
    /// Starring would exceed the 3-MVP podium for this deck.
    #[error("deck already has 3 MVPs")]
    MvpCapReached,
    /// Only mainboard cards can be MVPs.
    #[error("only mainboard cards can be MVPs")]
    MvpNotMainboard,
    /// The new printing is missing or belongs to a different card.
    #[error("printing belongs to a different card")]
    PrintingMismatch,
    /// The finish asked for is one the target printing isn't sold in.
    #[error("this printing doesn't come in that finish")]
    FinishNotSold,
    /// A raised quantity would take the deck past its card limit.
    #[error("card limit reached (mainboard, maybeboard, and sideboard all count toward it)")]
    LimitReached,
    /// [`UpdateDeckCardError::LimitReached`] for an account whose email isn't verified.
    #[error("card limit reached across all boards, verify your email to unlock more")]
    UnverifiedLimitReached,
    /// Database operation failed.
    #[error(transparent)]
    Database(anyhow::Error),
    /// Database returned invalid data after update.
    #[error("deck card updated but database returned invalid object: {0}")]
    DeckCardFromDb(anyhow::Error),
    /// Error retrieving deck for authorization check.
    #[error(transparent)]
    GetDeckProfileError(#[from] GetDeckProfileError),
    /// Requesting user doesn't own this deck.
    #[error("deck does not belong to requesting user")]
    Forbidden,
}
