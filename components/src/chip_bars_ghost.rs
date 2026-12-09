//! A chip chart while its screen loads.

use dioxus::prelude::*;

use crate::GhostText;

/// A `BarChart`'s chip grid while its screen loads: per row an empty chip whose label is that
/// row's `chips` wide, the track and the count, `suffixed` when the count carries a `%`.
#[component]
pub fn ChipBarsGhost(chips: Vec<u16>, #[props(default)] suffixed: bool) -> Element {
    let count = if suffixed { "width:4ch;" } else { "width:3ch;" };
    rsx! {
        div { style: "display:flex;flex-direction:column;gap:var(--space-1);padding:0 var(--space-3);",
            div { style: "display:grid;grid-template-columns:fit-content(50%) minmax(0,1fr) auto;column-gap:var(--space-2);align-items:center;",
                for (i, chars) in chips.into_iter().enumerate() {
                    div { key: "{i}", style: "padding:var(--space-1) 0;text-align:right;",
                        div { class: "chip ghost-box", style: "line-height: normal;", GhostText { chars } }
                    }
                    div { class: "skeleton-bar chart-track" }
                    span { style: "{count}font-size:0.7rem;text-align:right;",
                        GhostText { chars: 2 }
                    }
                }
            }
        }
    }
}
