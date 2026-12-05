//! The foil sheen over a card image: a rainbow wash for foil, a softer colorless one for etched
//! foil, nothing for matte paper.
//!
//! Every card image draws one through [`CardSheen`], placed last inside the image's own box (a
//! positioned box the image fills), so the sheen lies exactly over the art. Which finish shows is
//! the host's call: the copy's own finish where its deck entry records one, else the printing's
//! ([`Finish::of`]). Small images hold it still; big ones let it drift slowly, as light moves over
//! a foil ([`SheenMotion`]). Reduced motion holds every sheen still, and the Foil effect setting
//! off (`foil-effect-off` on the root) hides them all, as it does the lift's. The rules are in
//! `assets/magic.css`.

use dioxus::prelude::*;
use zwipe_ui::card::finish::Finish;

/// Whether a sheen holds still or drifts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SheenMotion {
    /// Held still: rows, thumbnails, stacks and grids, where many show at once.
    #[default]
    Still,
    /// Drifting slowly across the card and back: one big card on its own (a swipe card, a card's
    /// page, the printing picker's middle card).
    Drift,
}

impl SheenMotion {
    /// The `data-motion` value the stylesheet keys the drift on.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Still => "still",
            Self::Drift => "drift",
        }
    }
}

/// The sheen for `finish` moving as `motion` says, or nothing for [`Finish::Matte`]. Put it last
/// inside the image's positioned box; it takes no pointer events and hides from screen readers.
#[component]
pub fn CardSheen(finish: Finish, #[props(default)] motion: SheenMotion) -> Element {
    if finish == Finish::Matte {
        return rsx! {};
    }
    rsx! {
        span {
            class: "card-sheen",
            "data-finish": finish.name(),
            "data-motion": motion.name(),
            "aria-hidden": "true",
        }
    }
}
