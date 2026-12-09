//! Playstyle while it loads: the loaded page's own panels and grid, each
//! text a ghost bar in the element that holds it, so the swap to the real
//! page moves nothing.

use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::colors::Color;

use crate::inbound::chrome::ghost::{GhostChipRow, GhostPip, GhostShowRow, GhostText};

/// The Card roles chart's ghost chips, as wide as the roles' short labels.
const ROLE_CHIPS: [u16; 10] = [4, 4, 5, 5, 5, 5, 4, 5, 5, 5];
/// The Type row's chips: All, then Creature, Artifact, Enchantment, Sorcery and Land, the types
/// most staples lists hold, so the row wraps where the loaded row does.
const TYPE_CHIPS: [u16; 6] = [3, 8, 8, 11, 7, 4];

/// The Color row ghost's pips: a typical three-color staples list.
const STAPLE_GHOST_PIPS: usize = 3;

/// Ghost rows in each card list.
const LIST_ROWS: usize = 6;

/// One profile fold, open, its title `chars` wide, with a `?` ghost at the
/// header's end when `hint`.
#[component]
fn GhostPanel(chars: u16, #[props(default = true)] hint: bool, children: Element) -> Element {
    rsx! {
        components::DeckFoldGhost { chars, hint,
            div { class: "web-playstyle-fold-body", {children} }
        }
    }
}

/// Summary's rows, each label above its value: the deck count, then the top
/// identity and the top color, their pips tinted in their colors before the count.
#[component]
fn SummaryGhost() -> Element {
    rsx! {
        div { class: "flex-col",
            div { class: "settings-row info-row-stacked",
                span { class: "settings-row-label", GhostText { chars: 5 } }
                span { class: "info-row-value", GhostText { chars: 2 } }
            }
            for (label, pips) in [(10, &[Color::White, Color::Blue][..]), (9, &[Color::White][..])] {
                div { key: "{label}", class: "settings-row info-row-stacked",
                    span { class: "settings-row-label", GhostText { chars: label } }
                    span { class: "info-row-value identity-pips",
                        for &color in pips {
                            GhostPip { key: "{color:?}", color }
                        }
                        GhostText { chars: 2 }
                    }
                }
            }
        }
    }
}

/// The page while it loads, in the loaded page's layout: on a wide window
/// Summary beside Colors, Card roles beside Oracle tags, then Staples across
/// the page with its chip rows above it; below the breakpoint the same folds
/// in one column, every one open.
#[component]
pub fn PlaystyleSkeleton() -> Element {
    let staples = rsx! {
        GhostChipRow { label: 4, chips: TYPE_CHIPS.to_vec(), selected: 0 }
        // A typical three-color list, which fits one line on a phone; a five-color one wraps.
        GhostShowRow { label: 5, pips: STAPLE_GHOST_PIPS, art: false }
    };
    rsx! {
        div { class: "web-playstyle web-playstyle-grid web-page",
            div { class: "web-hero web-playstyle-summary-hero web-playstyle-cell",
                GhostPanel { chars: 7, hint: false, SummaryGhost {} }
            }
            div { class: "web-columns",
                div { class: "web-playstyle-profile",
                    div { class: "web-playstyle-cell web-playstyle-colors",
                        GhostPanel { chars: 6, components::ColorBarsGhost {} }
                    }
                    div { class: "web-playstyle-summary-inline",
                        GhostPanel { chars: 7, hint: false, SummaryGhost {} }
                    }
                    div { class: "web-playstyle-cell web-playstyle-roles",
                        GhostPanel { chars: 10, components::ChipBarsGhost { chips: ROLE_CHIPS.to_vec() } }
                    }
                    div { class: "web-playstyle-cell web-playstyle-tags",
                        GhostPanel { chars: 11, components::TagTableGhost {} }
                    }
                }
                div { class: "web-playstyle-list",
                    div { class: "web-playstyle-cell web-playstyle-staples",
                        components::CardListFoldGhost { chars: zwipe_ui::screens::playstyle::STAPLES_TITLE.len(), hint: true, rows: LIST_ROWS, {staples} }
                    }
                }
            }
        }
    }
}
