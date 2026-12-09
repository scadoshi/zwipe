//! Loading skeletons for the deck screens.

use components::{CardListFoldGhost, ProfileSectionGhost};
use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::colors::Color;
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

/// One chip in a [`ChipRowGhost`]: a chip of words, selected or not, or a chip holding one
/// color's pip.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ChipGhost {
    /// A chip whose label is these words.
    Text(String),
    /// A selected chip whose label is these words, in the selected chip's color.
    Selected(String),
    /// A chip holding this color's pip.
    Pip(Color),
}

impl ChipGhost {
    /// A chip of `words`, [`ChipGhost::Selected`] where the loaded chip will be selected.
    pub(crate) fn words(words: impl Into<String>, selected: bool) -> Self {
        if selected {
            Self::Selected(words.into())
        } else {
            Self::Text(words.into())
        }
    }
}

/// A `chip-row` with fixed labels while its screen loads: the plain label's
/// shape, then each of `chips`. Every chip is the live chip's own box
/// with its words or pip kept for their size and drawn invisible, so the
/// ghost row is the live row's size and its chips are empty. `trailing` ends
/// the row, as a control after the live row's chips does.
#[component]
pub(crate) fn ChipRowGhost(
    label: &'static str,
    chips: Vec<ChipGhost>,
    #[props(default)] trailing: Option<Element>,
) -> Element {
    rsx! {
        div { class: "chip-row", "aria-hidden": "true",
            span { class: "chip-row-label ghost-box", {label} }
            for (i, chip) in chips.into_iter().enumerate() {
                match chip {
                    ChipGhost::Text(words) => rsx! { components::ChipGhost { key: "{i}", label: words } },
                    ChipGhost::Selected(words) => rsx! { components::ChipGhost { key: "{i}", label: words, selected: true } },
                    ChipGhost::Pip(color) => rsx! {
                        button { key: "{i}", r#type: "button", class: "chip ghost-box", tabindex: "-1",
                            i { class: "ms ms-{color.to_short_name().to_lowercase()} ms-cost" }
                        }
                    },
                }
            }
            {trailing}
        }
    }
}

/// The Quick add row while its screen loads: the plain label's shape, and
/// the compact input as an empty bordered box.
#[component]
pub(crate) fn QuickAddSkeleton(label: &'static str) -> Element {
    rsx! {
        div { class: "chip-row",
            span { class: "chip-row-label ghost-box", {label} }
            div { class: "skeleton-input-compact" }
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
