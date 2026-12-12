//! Playstyle while it loads: the loaded page's own panels and grid, each
//! text a ghost bar in the element that holds it, so the swap to the real
//! page moves nothing.

use components::{CardRowGhost, PlainSectionGhost, ProfileSectionGhost, StaplesControlsGhost};
use dioxus::prelude::*;
use zwipe_ui::screens::playstyle::{STAPLES_TITLE, Section};

/// Ghost rows in each card list.
const LIST_ROWS: usize = 6;

/// One profile section, its title `chars` wide, with a `?` ghost after the
/// title when `hint`.
#[component]
fn GhostPanel(chars: usize, #[props(default = true)] hint: bool, children: Element) -> Element {
    rsx! {
        PlainSectionGhost { chars, hint,
            div { class: "web-playstyle-section-body", {children} }
        }
    }
}

/// The page while it loads, in the loaded page's layout: on a wide window
/// Summary across the page, then Colors, Card roles and Oracle tags, then
/// Staples across the page with its chip rows above it; below the breakpoint
/// the same sections in one column. Every section is open.
#[component]
pub fn PlaystyleSkeleton() -> Element {
    rsx! {
        div { class: "web-playstyle web-playstyle-grid web-page",
            div { class: "web-hero web-playstyle-summary-hero web-playstyle-cell",
                GhostPanel { chars: 7, hint: false, ProfileSectionGhost { section: Section::Summary } }
            }
            div { class: "web-columns",
                div { class: "web-playstyle-profile",
                    div { class: "web-playstyle-cell web-playstyle-colors",
                        GhostPanel { chars: 6, ProfileSectionGhost { section: Section::Colors } }
                    }
                    div { class: "web-playstyle-summary-inline",
                        GhostPanel { chars: 7, hint: false, ProfileSectionGhost { section: Section::Summary } }
                    }
                    div { class: "web-playstyle-cell web-playstyle-roles",
                        GhostPanel { chars: 10, ProfileSectionGhost { section: Section::Roles } }
                    }
                    div { class: "web-playstyle-cell web-playstyle-tags",
                        GhostPanel { chars: 11, ProfileSectionGhost { section: Section::Tags } }
                    }
                }
                div { class: "web-playstyle-list",
                    div { class: "web-playstyle-cell web-playstyle-staples",
                        PlainSectionGhost { chars: STAPLES_TITLE.len(), hint: true, class: "row-enter maybeboard-list",
                            StaplesControlsGhost {}
                            for i in 0..LIST_ROWS {
                                CardRowGhost { key: "{i}" }
                            }
                        }
                    }
                }
            }
        }
    }
}
