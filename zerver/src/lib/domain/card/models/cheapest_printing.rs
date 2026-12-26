//! The printing a card lands in one finish when an import names none.

use zwipe_core::domain::card::scryfall_data::ScryfallData;

/// A card's pick among its printings sold in one finish.
#[derive(Debug, Clone, PartialEq)]
pub struct CheapestPrinting {
    /// The printing picked.
    pub printing: ScryfallData,
    /// Whether its price in that finish is one to rank by. `false` means none of the card's
    /// printings sold in the finish has such a price, so the pick is only the newest.
    pub priced: bool,
}
