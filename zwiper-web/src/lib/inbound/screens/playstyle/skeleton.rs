//! Playstyle while it loads: the loaded page's own panels and grid, each
//! text a ghost bar in the element that holds it, so the swap to the real
//! page moves nothing.

use dioxus::prelude::*;
use zwipe_ui::screens::playstyle::Section;

use crate::inbound::chrome::ghost::{GhostChipRow, GhostShowRow};

/// The Type row's chips: All, then Creature, Artifact, Enchantment, Sorcery and Land, the types
/// most staples lists hold, so the row wraps where the loaded row does.
const TYPE_CHIPS: [u16; 6] = [3, 8, 8, 11, 7, 4];

/// The Color row ghost's pips: a typical three-color staples list.
const STAPLE_GHOST_PIPS: usize = 3;

/// Ghost rows in each card list.
const LIST_ROWS: usize = 6;

/// One profile fold, its title `chars` wide, with a `?` ghost at the
/// header's end when `hint`, shut when `folded`.
#[component]
fn GhostPanel(
    chars: usize,
    #[props(default = true)] hint: bool,
    #[props(default)] folded: bool,
    children: Element,
) -> Element {
    rsx! {
        components::DeckFoldGhost { chars, hint, folded,
            div { class: "web-playstyle-fold-body", {children} }
        }
    }
}

/// The page while it loads, in the loaded page's layout: on a wide window
/// Summary beside Colors, Card roles beside Oracle tags, then Staples across
/// the page with its chip rows above it, every fold open; below the
/// breakpoint (not `wide`) the same folds in one column, only Colors open.
#[component]
pub fn PlaystyleSkeleton(wide: bool) -> Element {
    let shut = |section: Section| !wide && !section.opens_on_entry();
    let staples = rsx! {
        GhostChipRow { label: 4, chips: TYPE_CHIPS.to_vec(), selected: 0 }
        // A typical three-color list, which fits one line on a phone; a five-color one wraps.
        GhostShowRow { label: 5, pips: STAPLE_GHOST_PIPS, art: false }
    };
    rsx! {
        div { class: "web-playstyle web-playstyle-grid web-page",
            div { class: "web-hero web-playstyle-summary-hero web-playstyle-cell",
                GhostPanel { chars: 7, hint: false, components::ProfileSectionGhost { section: Section::Summary } }
            }
            div { class: "web-columns",
                div { class: "web-playstyle-profile",
                    div { class: "web-playstyle-cell web-playstyle-colors",
                        GhostPanel { chars: 6, components::ProfileSectionGhost { section: Section::Colors } }
                    }
                    div { class: "web-playstyle-summary-inline",
                        GhostPanel { chars: 7, hint: false, folded: shut(Section::Summary), components::ProfileSectionGhost { section: Section::Summary } }
                    }
                    div { class: "web-playstyle-cell web-playstyle-roles",
                        GhostPanel { chars: 10, folded: shut(Section::Roles), components::ProfileSectionGhost { section: Section::Roles } }
                    }
                    div { class: "web-playstyle-cell web-playstyle-tags",
                        GhostPanel { chars: 11, folded: shut(Section::Tags), components::ProfileSectionGhost { section: Section::Tags } }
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
