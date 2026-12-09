//! Loading skeletons for the deck screens.

// The export screen draws its row ghost under these names.
use components::{CardListFoldGhost, ProfileSectionGhost};
pub(crate) use components::{ChipGhostItem as ChipGhost, ChipRowGhost};
use dioxus::prelude::*;
use zwipe_ui::screens::playstyle::Section;

/// Playstyle's profile sections while the first load is in flight, each under its group head's
/// ghost, Colors open and the rest shut, as they arrive.
#[component]
pub(crate) fn BuilderProfileSkeleton() -> Element {
    rsx! {
        for section in Section::ALL {
            CardListFoldGhost {
                key: "{section.title()}",
                chars: section.title().len(),
                hint: section != Section::Summary,
                shut: !section.opens_on_entry(),
                ProfileSectionGhost { section }
            }
        }
    }
}
