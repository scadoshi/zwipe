//! The newest set Home shows: the same for every user, so the deck service
//! reads it once and keeps it for a while.

use uuid::Uuid;

/// The newest released main set and the oracle id of the card shown for it.
///
/// A main set is an expansion or a core set released on or before today with
/// cards in the catalog. Its card is its priciest English paper printing that
/// is not a promo, by Scryfall's USD price, ties by collector number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewestSetPick {
    /// The set code.
    pub code: String,
    /// The set's name.
    pub name: String,
    /// The card's oracle id.
    pub oracle_id: Uuid,
}
