//! The finish a lifted card draws with: matte paper, foil or etched foil.
//!
//! Scryfall's `finishes` lists the finishes a printing is sold in, and zwipe stores no finish for
//! the copy a user owns. A printing that comes in nonfoil is drawn as that nonfoil copy, the
//! common one, so only a printing sold in foil alone or etched alone shines. `frame_effects` and
//! `promo_types` name frame and promo treatments (showcase, surge foil, galaxy foil and the
//! like), not the finish of the copy in hand, so neither turns a shine on.

use zwipe_core::domain::card::scryfall_data::ScryfallData;

/// How a lifted card's face takes the light.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Finish {
    /// Printed paper with no shine: every printing sold in nonfoil, and one whose finishes are
    /// unknown.
    Matte,
    /// A light moving sheen: a printing sold in foil and not in nonfoil.
    Foil,
    /// A fainter sheen with no color: a printing sold only in etched foil.
    Etched,
}

impl Finish {
    /// The finish `card` draws with: [`Finish::Matte`] when it comes in nonfoil or lists no
    /// finish, else [`Finish::Foil`] when it comes in foil, else [`Finish::Etched`] when it comes
    /// in etched foil.
    #[must_use]
    pub fn of(card: &ScryfallData) -> Self {
        let sold = |finish: &str| card.finishes.iter().any(|f| f == finish);
        if sold("nonfoil") {
            Self::Matte
        } else if sold("foil") {
            Self::Foil
        } else if sold("etched") {
            Self::Etched
        } else {
            Self::Matte
        }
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
    fn a_promo_foil_treatment_alone_turns_no_shine_on() {
        let mut sd = sold_in(&["nonfoil", "foil"]);
        sd.promo_types = Some(vec!["surgefoil".to_owned()]);
        sd.frame_effects = Some(vec!["etched".to_owned()]);
        assert_eq!(Finish::of(&sd), Finish::Matte);
    }
}
