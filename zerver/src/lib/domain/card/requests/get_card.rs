//! Get card operation (complete card data).
//!
//! Retrieves both Scryfall data and application metadata for cards.

use thiserror::Error;

use crate::domain::card::requests::get_card_profile::GetCardProfileError;
use crate::domain::card::requests::get_scryfall_data::GetScryfallDataError;

/// Errors that can occur when retrieving card data.
///
/// Combines errors from getting Scryfall data and card profile.
#[derive(Debug, Error)]
pub enum GetCardError {
    /// Error retrieving Scryfall data (card attributes from Scryfall API).
    #[error(transparent)]
    GetScryfallDataError(#[from] GetScryfallDataError),
    /// Error retrieving card profile (application metadata).
    #[error(transparent)]
    GetCardProfileError(#[from] GetCardProfileError),
}
