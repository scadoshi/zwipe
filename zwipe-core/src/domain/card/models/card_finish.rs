//! The finish of a physical copy of a card: nonfoil, foil or etched foil.
//!
//! Scryfall lists the finishes a printing is sold in (`finishes`); a copy has exactly one of them.
//! [`CardFinish::default_for`] is the copy assumed when nothing says otherwise: the nonfoil where
//! the printing comes in nonfoil, else the foil, else the etched foil. Its prices are the
//! printing's prices in that finish ([`CardFinish::usd`], [`CardFinish::eur`]).

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::domain::card::scryfall_data::ScryfallData;

/// Returned when a string names no finish.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("invalid card finish")]
pub struct InvalidCardFinish;

/// The finish of one copy of a card, as Scryfall names it in `finishes`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum CardFinish {
    /// Printed paper with no foil.
    #[default]
    Nonfoil,
    /// Traditional foil.
    Foil,
    /// Etched foil.
    Etched,
}

impl CardFinish {
    /// Every finish, in Scryfall's order.
    pub const ALL: [Self; 3] = [Self::Nonfoil, Self::Foil, Self::Etched];

    /// The lowercase name Scryfall and the database use: `nonfoil`, `foil` or `etched`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Nonfoil => "nonfoil",
            Self::Foil => "foil",
            Self::Etched => "etched",
        }
    }

    /// The name a person reads: `Nonfoil`, `Foil` or `Etched`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Nonfoil => "Nonfoil",
            Self::Foil => "Foil",
            Self::Etched => "Etched",
        }
    }

    /// Whether `card`, a printing, is sold in this finish.
    #[must_use]
    pub fn is_sold(self, card: &ScryfallData) -> bool {
        card.finishes.iter().any(|f| f == self.as_str())
    }

    /// The finishes `card` is sold in, in [`CardFinish::ALL`]'s order. Empty when Scryfall lists
    /// none.
    #[must_use]
    pub fn sold(card: &ScryfallData) -> Vec<Self> {
        Self::ALL.into_iter().filter(|f| f.is_sold(card)).collect()
    }

    /// The copy assumed where nothing records one: the nonfoil when `card` comes in nonfoil, else
    /// the foil, else the etched foil, and the nonfoil when Scryfall lists no finish.
    #[must_use]
    pub fn default_for(card: &ScryfallData) -> Self {
        Self::sold(card).first().copied().unwrap_or_default()
    }

    /// The finish a copy of `card` has: `chosen` where it is one the printing is sold in, else
    /// [`CardFinish::default_for`].
    #[must_use]
    pub fn or_default_for(chosen: Option<Self>, card: &ScryfallData) -> Self {
        chosen
            .filter(|f| f.is_sold(card))
            .unwrap_or_else(|| Self::default_for(card))
    }

    /// The printing's USD price in this finish, as Scryfall sends it.
    #[must_use]
    pub fn usd(self, card: &ScryfallData) -> Option<&str> {
        let prices = &card.prices;
        match self {
            Self::Nonfoil => prices.usd.as_deref(),
            Self::Foil => prices.usd_foil.as_deref(),
            Self::Etched => prices.usd_etched.as_deref(),
        }
    }

    /// The printing's EUR price in this finish, as Scryfall sends it.
    #[must_use]
    pub fn eur(self, card: &ScryfallData) -> Option<&str> {
        let prices = &card.prices;
        match self {
            Self::Nonfoil => prices.eur.as_deref(),
            Self::Foil => prices.eur_foil.as_deref(),
            Self::Etched => prices.eur_etched.as_deref(),
        }
    }
}

impl fmt::Display for CardFinish {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for CardFinish {
    type Err = InvalidCardFinish;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|f| f.as_str() == s)
            .ok_or(InvalidCardFinish)
    }
}

impl TryFrom<String> for CardFinish {
    type Error = InvalidCardFinish;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sold_in(finishes: &[&str]) -> ScryfallData {
        let mut card = crate::test_utils::make_card("Finished").scryfall_data;
        card.finishes = finishes.iter().map(|f| (*f).to_owned()).collect();
        card
    }

    #[test]
    fn names_round_trip_through_str_and_serde() {
        for finish in CardFinish::ALL {
            assert_eq!(finish.as_str().parse::<CardFinish>(), Ok(finish));
            let json = serde_json::to_string(&finish).unwrap();
            assert_eq!(json, format!("\"{finish}\""));
            assert_eq!(serde_json::from_str::<CardFinish>(&json).unwrap(), finish);
        }
        assert_eq!("shiny".parse::<CardFinish>(), Err(InvalidCardFinish));
    }

    #[test]
    fn the_default_copy_is_the_nonfoil_where_there_is_one() {
        assert_eq!(
            CardFinish::default_for(&sold_in(&["nonfoil", "foil"])),
            CardFinish::Nonfoil
        );
        assert_eq!(
            CardFinish::default_for(&sold_in(&["foil", "etched"])),
            CardFinish::Foil
        );
        assert_eq!(
            CardFinish::default_for(&sold_in(&["etched"])),
            CardFinish::Etched
        );
        assert_eq!(CardFinish::default_for(&sold_in(&[])), CardFinish::Nonfoil);
    }

    #[test]
    fn a_chosen_finish_the_printing_is_not_sold_in_falls_back_to_the_default() {
        let both = sold_in(&["nonfoil", "foil"]);
        assert_eq!(
            CardFinish::or_default_for(Some(CardFinish::Foil), &both),
            CardFinish::Foil
        );
        assert_eq!(
            CardFinish::or_default_for(Some(CardFinish::Etched), &both),
            CardFinish::Nonfoil
        );
        assert_eq!(CardFinish::or_default_for(None, &both), CardFinish::Nonfoil);
    }

    #[test]
    fn prices_follow_the_finish() {
        let mut card = sold_in(&["nonfoil", "foil", "etched"]);
        card.prices.usd = Some("1.00".to_owned());
        card.prices.usd_foil = Some("2.00".to_owned());
        card.prices.usd_etched = Some("3.00".to_owned());
        card.prices.eur_foil = Some("1.80".to_owned());
        assert_eq!(CardFinish::Nonfoil.usd(&card), Some("1.00"));
        assert_eq!(CardFinish::Foil.usd(&card), Some("2.00"));
        assert_eq!(CardFinish::Etched.usd(&card), Some("3.00"));
        assert_eq!(CardFinish::Foil.eur(&card), Some("1.80"));
        assert_eq!(CardFinish::Nonfoil.eur(&card), None);
    }
}
