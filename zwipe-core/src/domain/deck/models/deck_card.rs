//! Deck-card join entity.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::board::Board;
use crate::domain::card::card_finish::CardFinish;
use crate::domain::card::scryfall_data::ScryfallData;
use crate::domain::deck::Quantity;

/// A card in a deck (join table entity).
///
/// Represents the many-to-many relationship between decks and cards.
/// Each entry specifies which card, in which deck, and how many copies.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeckCard {
    /// The deck containing this card.
    pub deck_id: Uuid,
    /// The selected printing (Scryfall data ID).
    pub scryfall_data_id: Uuid,
    /// The logical card identity (shared across all printings).
    pub oracle_id: Uuid,
    /// How many copies (1-99, validated against deck copy limit).
    pub quantity: Quantity,
    /// Which board this card belongs to (deck, maybeboard, or sideboard).
    pub board: Board,
    /// When this card was starred as a deck MVP; `None` = not an MVP.
    /// The timestamp is the vesting clock (global signal counts a star after
    /// 3 days). Mainboard-only; up to 3 per deck (enforced server-side).
    /// `#[serde(default)]` so new clients parse old servers and vice versa.
    #[serde(default)]
    pub mvp_at: Option<DateTime<Utc>>,
    /// Whether the owner has flagged this card, on the owner's deck and its shared link alike.
    /// `#[serde(default)]` so new clients parse old servers and vice versa.
    #[serde(default)]
    pub flagged: bool,
    /// The finish of the owner's copy: nonfoil unless the owner picked foil or etched. Checked
    /// against the printing's finishes on every write; a stored finish the printing isn't sold in
    /// (an older row on a foil-only printing) reads as the printing's default through
    /// [`DeckCard::shown_finish`]. `#[serde(default)]` so new clients parse old servers and vice
    /// versa.
    #[serde(default)]
    pub finish: CardFinish,
}

impl DeckCard {
    /// The finish the copy of `printing` (this entry's printing) has: the stored one where the
    /// printing is sold in it, else the printing's default ([`CardFinish::default_for`]).
    #[must_use]
    pub fn shown_finish(&self, printing: &ScryfallData) -> CardFinish {
        CardFinish::or_default_for(Some(self.finish), printing)
    }
}
