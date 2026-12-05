//! Card domain types shared between frontend and backend.

pub mod card_finish;
pub mod card_profile;
pub mod card_role;
pub mod keyword;
pub mod lookup;
pub mod oracle_tag;
pub mod oracle_tag_examples;
pub mod scryfall_data;
pub mod search_card;
pub mod set_catalog;
pub mod slug;
pub mod synergy;

use card_profile::CardProfile;
use scryfall_data::ScryfallData;
use serde::{Deserialize, Serialize};

/// Complete MTG card data combining internal metadata and Scryfall card information.
///
/// Aggregates:
/// - **`card_profile`**: Internal card metadata (sync timestamps, database ID)
/// - **`scryfall_data`**: Complete Scryfall card object (~100 fields)
#[derive(Debug, Clone, Serialize, PartialEq, Deserialize)]
pub struct Card {
    /// Internal card metadata and sync information.
    pub card_profile: CardProfile,
    /// Complete Scryfall card data (gameplay, print, and core fields).
    pub scryfall_data: ScryfallData,
}

impl Card {
    /// Creates a new card from profile and Scryfall data.
    #[must_use]
    pub fn new(card_profile: CardProfile, scryfall_data: ScryfallData) -> Self {
        Self {
            card_profile,
            scryfall_data,
        }
    }
}
