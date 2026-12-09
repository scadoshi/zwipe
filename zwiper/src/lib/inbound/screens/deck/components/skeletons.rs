//! Loading skeletons for the deck screens.

use components::{CardListFoldGhost, ChipBarsGhost, ColorBarsGhost, TagTableGhost};
use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::colors::Color;

/// Playstyle's profile sections while the first load is in flight, each under its group head's
/// ghost and open, as the loaded ones are: Colors on its ghost bars, Summary on its rows, Card
/// roles on its chip bars and Oracle tags on its table.
#[component]
pub(crate) fn BuilderProfileSkeleton() -> Element {
    rsx! {
        CardListFoldGhost { chars: 6, hint: true, ColorBarsGhost {} }
        CardListFoldGhost { chars: 7,
            div { style: "display:flex;flex-direction:column;",
                for (i , (label , value)) in [(5, 2), (10, 4), (9, 4)].into_iter().enumerate() {
                    div { key: "{i}", class: "settings-row",
                        span { class: "settings-row-label",
                            span { class: "skeleton-bar ghost-text", style: "width: {label}ch;" }
                        }
                        span { class: "info-row-value",
                            span { class: "skeleton-bar ghost-text", style: "width: {value}ch;" }
                        }
                    }
                }
            }
        }
        CardListFoldGhost { chars: 10, hint: true,
            ChipBarsGhost { chips: vec![4, 4, 5, 5, 5, 5, 4, 5, 5, 5] }
        }
        CardListFoldGhost { chars: 11, hint: true, TagTableGhost {} }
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
