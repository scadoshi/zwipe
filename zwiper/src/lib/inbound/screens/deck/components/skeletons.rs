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

#[component]
pub(crate) fn DeckCardListSkeleton() -> Element {
    // Grouped rows only: the identity header ghosts in place in the view, and
    // the view swaps its quick add and chip rows for ghosts beside this.
    rsx! {
        div { class: "skeleton-card-list",
            div { class: "skeleton-card-group",
                div { class: "skeleton-card-group-header",
                    div { class: "skeleton-bar skeleton-card-bar-header" }
                }
                div { class: "skeleton-card-row",
                    div { class: "skeleton-bar skeleton-card-thumb" }
                    div { class: "skeleton-bar skeleton-card-bar-row" }
                }
            }
            div { class: "skeleton-card-group",
                div { class: "skeleton-card-group-header",
                    div { class: "skeleton-bar skeleton-card-bar-header skeleton-card-bar-header-wide" }
                }
                for i in 0..6 {
                    div { key: "{i}", class: "skeleton-card-row",
                        div { class: "skeleton-bar skeleton-card-thumb" }
                        div { class: "skeleton-bar skeleton-card-bar-row" }
                    }
                }
            }
        }
    }
}
