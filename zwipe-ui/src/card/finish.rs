//! The finish a lifted card draws with: matte paper, foil or etched foil.
//!
//! Scryfall's `finishes` lists the finishes a printing is sold in, and zwipe stores no finish for
//! the copy a user owns. A printing that comes in nonfoil is drawn as that nonfoil copy, the
//! common one, so a printing sold in foil alone or etched alone shines, and one sold in nonfoil
//! shines only when its `promo_types` name a foil treatment ([`FOIL_PROMO_TYPES`]: surge foil,
//! galaxy foil and the like), the foil being the reason to look at that printing. `frame_effects`
//! never turns a shine on.

use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::card::scryfall_data::ScryfallData;

/// The Scryfall `promo_types` that name a foil treatment, each of which makes a printing draw
/// as [`Finish::Foil`] even when it is also sold in nonfoil. Promo types that name where a card
/// came from (prerelease, promo pack), its stock (thick, plastic, metal) or a print effect that is
/// not a foil (embossed, poster) are left out.
pub const FOIL_PROMO_TYPES: [&str; 24] = [
    "chocobotrackfoil",
    "confettifoil",
    "cosmicfoil",
    "dazzlefoil",
    "doublerainbow",
    "dragonscalefoil",
    "facetfoil",
    "firstplacefoil",
    "fracturefoil",
    "galaxyfoil",
    "gilded",
    "halofoil",
    "invisibleink",
    "manafoil",
    "neonink",
    "oilslick",
    "rainbowfoil",
    "raisedfoil",
    "ripplefoil",
    "silverfoil",
    "singularityfoil",
    "stepandcompleat",
    "surgefoil",
    "textured",
];

/// How a lifted card's face takes the light.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Finish {
    /// Printed paper with no shine: every printing sold in nonfoil, and one whose finishes are
    /// unknown.
    Matte,
    /// A light moving sheen: a printing sold in foil and not in nonfoil, or one with a foil
    /// treatment in [`FOIL_PROMO_TYPES`].
    Foil,
    /// A fainter sheen with no color: a printing sold only in etched foil.
    Etched,
}

impl Finish {
    /// The finish `card` draws with: [`Finish::Foil`] when it comes in nonfoil with a foil
    /// treatment, [`Finish::Matte`] when it comes in nonfoil without one or lists no finish, else
    /// [`Finish::Foil`] when it comes in foil, else [`Finish::Etched`] when it comes in etched foil.
    #[must_use]
    pub fn of(card: &ScryfallData) -> Self {
        let sold = |finish: &str| card.finishes.iter().any(|f| f == finish);
        let foil_promo = card
            .promo_types
            .iter()
            .flatten()
            .any(|p| FOIL_PROMO_TYPES.contains(&p.as_str()));
        if sold("nonfoil") {
            if foil_promo { Self::Foil } else { Self::Matte }
        } else if sold("foil") {
            Self::Foil
        } else if sold("etched") {
            Self::Etched
        } else {
            Self::Matte
        }
    }

    /// The finish a copy of `card` draws with: its own finish where its deck entry records one
    /// (`copy`), else the printing's ([`Finish::of`]). A foil or etched copy shines as such; a
    /// nonfoil copy draws as the printing does, so a foil treatment still shines.
    #[must_use]
    pub fn shown(card: &ScryfallData, copy: Option<CardFinish>) -> Self {
        match copy {
            Some(CardFinish::Foil) => Self::Foil,
            Some(CardFinish::Etched) => Self::Etched,
            Some(CardFinish::Nonfoil) | None => Self::of(card),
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
    fn a_foil_treatment_shines_even_when_the_printing_also_comes_in_nonfoil() {
        for promo in FOIL_PROMO_TYPES {
            let mut sd = sold_in(&["nonfoil", "foil"]);
            sd.promo_types = Some(vec!["boosterfun".to_owned(), promo.to_owned()]);
            assert_eq!(Finish::of(&sd), Finish::Foil, "{promo}");
        }
    }

    #[test]
    fn a_promo_type_that_is_not_a_foil_treatment_and_an_etched_frame_turn_no_shine_on() {
        let mut sd = sold_in(&["nonfoil", "foil"]);
        sd.promo_types = Some(vec!["prerelease".to_owned(), "embossed".to_owned()]);
        sd.frame_effects = Some(vec!["etched".to_owned()]);
        assert_eq!(Finish::of(&sd), Finish::Matte);
    }

    #[test]
    fn the_foil_treatments_are_sorted_and_named_once() {
        let mut sorted = FOIL_PROMO_TYPES.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted, FOIL_PROMO_TYPES.to_vec());
    }
}
