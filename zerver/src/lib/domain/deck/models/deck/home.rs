//! Home's own data: this and last week's swipe outcomes per day, the card in
//! the most of the user's decks and the card they added last.

use std::collections::HashSet;

use chrono::{DateTime, NaiveDate, Utc};
use uuid::Uuid;
use zwipe_core::domain::card::Card;

use crate::domain::deck::models::deck::activity::SwipeOutcomes;
use crate::domain::deck::models::deck::commander_suggestions::MainboardCard;

/// One day's swipe outcomes, a day of the viewer's zone or of UTC without one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutcomeDay {
    /// The date.
    pub day: NaiveDate,
    /// What that day's swipes on dealt cards came to.
    pub outcomes: SwipeOutcomes,
}

/// The deck card added most recently, before its card is fetched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastAddedRow {
    /// The deck it was added to.
    pub deck_id: Uuid,
    /// That deck's name.
    pub deck_name: String,
    /// The printing the deck holds.
    pub scryfall_data_id: Uuid,
    /// When it was added.
    pub added_at: DateTime<Utc>,
}

/// What the repository reads for [`Home`], with the last card added as a
/// printing id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeCounts {
    /// Today, in the viewer's zone or in UTC without one.
    pub through: NaiveDate,
    /// Days with any outcome from the Monday a week before `through`'s week
    /// through `through`, oldest first.
    pub week: Vec<OutcomeDay>,
    /// The deck card added most recently, on any board.
    pub last_added: Option<LastAddedRow>,
}

/// The card in the most of the user's decks.
#[derive(Debug, Clone, PartialEq)]
pub struct MostUsed {
    /// The printing on the most recently updated deck that has the card.
    pub card: Card,
    /// Decks with the card on their mainboard.
    pub decks: u32,
    /// Decks with any mainboard card.
    pub of_decks: u32,
}

/// The deck card added most recently, with its card.
#[derive(Debug, Clone, PartialEq)]
pub struct LastAdded {
    /// The printing the deck holds.
    pub card: Card,
    /// The deck it was added to.
    pub deck_id: Uuid,
    /// That deck's name.
    pub deck_name: String,
    /// When it was added.
    pub added_at: DateTime<Utc>,
}

/// Home's own data.
#[derive(Debug, Clone, PartialEq)]
pub struct Home {
    /// Today, in the viewer's zone or in UTC without one.
    pub through: NaiveDate,
    /// This calendar week's and the last's days with any outcome, oldest
    /// first.
    pub week: Vec<OutcomeDay>,
    /// The first staple, `None` when no card is in two decks.
    pub most_used: Option<MostUsed>,
    /// The deck card added most recently, `None` when no deck has a card.
    pub last_added: Option<LastAdded>,
}

/// How many decks `cards` come from: the decks with any mainboard card.
#[must_use]
pub fn mainboard_decks(cards: &[MainboardCard]) -> u32 {
    let decks: HashSet<Uuid> = cards.iter().map(|card| card.deck_id).collect();
    u32::try_from(decks.len()).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(deck: u128, card: u128) -> MainboardCard {
        MainboardCard {
            deck_id: Uuid::from_u128(deck),
            oracle_id: Uuid::from_u128(card),
            scryfall_data_id: Uuid::from_u128(card),
            name: format!("Card {card}"),
            type_line: None,
        }
    }

    #[test]
    fn decks_count_once_however_many_cards_they_hold() {
        assert_eq!(mainboard_decks(&[]), 0);
        assert_eq!(
            mainboard_decks(&[row(1, 10), row(1, 11), row(2, 10), row(3, 12)]),
            3
        );
    }
}
