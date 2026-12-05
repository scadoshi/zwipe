//! The finish a lifted card draws with: matte paper, foil or etched foil.
//!
//! The copy's finish decides: a foil copy shines, an etched copy takes the etched sheen, and a
//! nonfoil copy is matte paper, whatever foil treatment (`promo_types`) or frame effect its
//! printing has. A printing with no copy recorded draws as its default copy
//! ([`CardFinish::default_for`]), so one sold in foil alone or etched alone shines.

use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::card::scryfall_data::ScryfallData;

/// How a lifted card's face takes the light.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Finish {
    /// Printed paper with no shine: a nonfoil copy.
    Matte,
    /// A light moving sheen: a foil copy.
    Foil,
    /// A fainter sheen with no color: an etched foil copy.
    Etched,
}

impl From<CardFinish> for Finish {
    fn from(finish: CardFinish) -> Self {
        match finish {
            CardFinish::Nonfoil => Self::Matte,
            CardFinish::Foil => Self::Foil,
            CardFinish::Etched => Self::Etched,
        }
    }
}

impl Finish {
    /// The finish `card` draws with where no copy is recorded: its default copy's
    /// ([`CardFinish::default_for`]).
    #[must_use]
    pub fn of(card: &ScryfallData) -> Self {
        Self::shown(card, None)
    }

    /// The finish a copy of `card` draws with: its own finish where its deck entry records one
    /// the printing is sold in (`copy`), else the printing's default copy's.
    #[must_use]
    pub fn shown(card: &ScryfallData, copy: Option<CardFinish>) -> Self {
        Self::from(CardFinish::or_default_for(copy, card))
    }

    /// The `data-finish` value the stylesheet keys the sheen on.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Matte => "matte",
            Self::Foil => "foil",
            Self::Etched => "etched",
        }
    }
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::card::Card;

    use super::*;

    /// A real card, as the API serves it, sold in `finishes`.
    fn sold_in(finishes: &[&str]) -> ScryfallData {
        let card: Card = serde_json::from_str(include_str!("../test_support/card.json")).unwrap();
        let mut sd = card.scryfall_data;
        sd.finishes = finishes.iter().map(|f| (*f).to_owned()).collect();
        sd
    }

    #[test]
    fn a_printing_sold_in_nonfoil_is_matte_whatever_else_it_comes_in() {
        for finishes in [
            &["nonfoil"][..],
            &["nonfoil", "foil"],
            &["nonfoil", "etched"],
            &["nonfoil", "foil", "etched"],
        ] {
            assert_eq!(
                Finish::of(&sold_in(finishes)),
                Finish::Matte,
                "{finishes:?}"
            );
        }
    }

    #[test]
    fn a_copy_s_own_finish_decides_and_a_nonfoil_copy_draws_as_its_printing() {
        let both = sold_in(&["nonfoil", "foil", "etched"]);
        assert_eq!(Finish::shown(&both, Some(CardFinish::Foil)), Finish::Foil);
        assert_eq!(
            Finish::shown(&both, Some(CardFinish::Etched)),
            Finish::Etched
        );
        assert_eq!(
            Finish::shown(&both, Some(CardFinish::Nonfoil)),
            Finish::Matte
        );
        assert_eq!(Finish::shown(&both, None), Finish::Matte);
        assert_eq!(Finish::shown(&sold_in(&["foil"]), None), Finish::Foil);
    }

    #[test]
    fn a_printing_sold_only_in_foil_shines() {
        assert_eq!(Finish::of(&sold_in(&["foil"])), Finish::Foil);
        assert_eq!(Finish::of(&sold_in(&["foil", "etched"])), Finish::Foil);
    }

    #[test]
    fn a_printing_sold_only_in_etched_foil_takes_the_etched_sheen() {
        assert_eq!(Finish::of(&sold_in(&["etched"])), Finish::Etched);
    }

    #[test]
    fn a_printing_with_no_finishes_is_matte() {
        assert_eq!(Finish::of(&sold_in(&[])), Finish::Matte);
    }

    #[test]
    fn a_treatment_or_an_etched_frame_shines_only_as_a_foil_copy() {
        let mut both = sold_in(&["nonfoil", "foil"]);
        both.promo_types = Some(vec!["boosterfun".to_owned(), "surgefoil".to_owned()]);
        both.frame_effects = Some(vec!["etched".to_owned()]);
        assert_eq!(Finish::of(&both), Finish::Matte);
        assert_eq!(
            Finish::shown(&both, Some(CardFinish::Nonfoil)),
            Finish::Matte
        );
        assert_eq!(Finish::shown(&both, Some(CardFinish::Foil)), Finish::Foil);

        let mut nonfoil_only = sold_in(&["nonfoil"]);
        nonfoil_only.promo_types = Some(vec!["ripplefoil".to_owned()]);
        assert_eq!(Finish::of(&nonfoil_only), Finish::Matte);
    }
}
