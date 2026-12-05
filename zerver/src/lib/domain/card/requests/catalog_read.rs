//! The error every catalog read shares: the artist, card type, keyword, language, oracle tag,
//! oracle word and set lists that filters and pickers offer.

use thiserror::Error;

/// A catalog list could not be read.
#[derive(Debug, Error)]
pub enum CatalogReadError {
    /// Database operation failed.
    #[error(transparent)]
    Database(anyhow::Error),
}
