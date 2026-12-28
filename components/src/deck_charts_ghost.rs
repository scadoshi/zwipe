//! Mana's and Cards' charts while a deck loads: each chart's heading and its shapes at the loaded
//! ones' sizes, so what loads takes their place without moving the page.

use dioxus::prelude::*;

use crate::GhostText;
use crate::deck_colors::DeckColorsGhost;
use crate::deck_stats::StatHints;
use crate::role_odds::RoleOddsGhost;

/// The mana curve's columns, in percent: a typical spread.
const CURVE: [u8; 7] = [20, 45, 70, 100, 60, 35, 25];

/// The first Oracle tags' names with their counts, in characters: a typical deck's.
const TAGS: [u16; 8] = [15, 9, 28, 11, 19, 27, 21, 10];

/// A chart's heading `chars` wide, with its `?` where the client has hints and `aside`
/// characters at the row's right end.
#[component]
fn HeadGhost(chars: u16, #[props(default)] aside: Option<u16>) -> Element {
    let hinted = try_use_context::<StatHints>().is_some();
    rsx! {
        div { class: if aside.is_some() { "chart-label chart-label-wide" } else { "chart-label" },
            span { class: "chart-title", GhostText { chars } }
            if hinted {
                span { class: "info-button ghost-box", "?" }
            }
            if let Some(chars) = aside {
                span { class: "chart-aside", GhostText { chars } }
            }
        }
    }
}

/// Mana's body: the curve and the colors.
#[component]
pub(crate) fn ManaBodyGhost() -> Element {
    rsx! {
        div { class: "deck-stat-body",
            div { class: "chart-block",
                HeadGhost { chars: 10, aside: 11 }
                div { class: "curve-ghost",
                    for (i, tall) in CURVE.into_iter().enumerate() {
                        span { key: "{i}", class: "skeleton-bar", style: "height: {tall}%" }
                    }
                }
            }
            div { class: "chart-block",
                HeadGhost { chars: 6 }
                DeckColorsGhost {}
            }
        }
    }
}

/// Cards' body: the types' line, the roles and the first Oracle tags.
#[component]
pub(crate) fn CardsBodyGhost() -> Element {
    rsx! {
        div { class: "deck-stat-body",
            div { class: "chart-block",
                HeadGhost { chars: 5, aside: 19 }
                div { class: "skeleton-bar types-ghost" }
            }
            div { class: "chart-block",
                HeadGhost { chars: 10 }
                RoleOddsGhost {}
            }
            div { class: "chart-block",
                HeadGhost { chars: 11 }
                div { class: "tag-counts",
                    for (i, chars) in TAGS.into_iter().enumerate() {
                        span { key: "{i}", class: "chip ghost-box", GhostText { chars } }
                    }
                }
                div { class: "chart-see-more",
                    span { class: "btn-action ghost-box", GhostText { chars: 9 } }
                }
            }
        }
    }
}
