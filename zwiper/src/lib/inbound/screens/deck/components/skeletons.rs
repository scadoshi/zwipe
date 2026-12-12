//! Loading skeletons for the deck screens.

// The export screen draws its row ghost under these names.
pub(crate) use components::{ChipGhostItem as ChipGhost, ChipRowGhost};
use components::{PlainSectionGhost, ProfileSectionGhost};
use dioxus::prelude::*;
use zwipe_ui::screens::playstyle::Section;

/// Playstyle's profile sections while the first load is in flight, each under its heading's
/// ghost and every one open, as they arrive.
#[component]
pub(crate) fn BuilderProfileSkeleton() -> Element {
    rsx! {
        for section in Section::ALL {
            PlainSectionGhost {
                key: "{section.title()}",
                chars: section.title().len(),
                hint: section != Section::Summary,
                class: "row-enter",
                ProfileSectionGhost { section }
            }
        }
    }
}
