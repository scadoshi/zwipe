//! A [`crate::StatsStrip`] while its figures load: each figure and its label a ghost bar in the
//! element that holds it, and the source chips in their own boxes with their words drawn
//! invisible, so the strip lands at its size with no number shown before the real ones.

use dioxus::prelude::*;

/// The strip's ghost: a figure per label in `labels`, then a chip per words in `chips`.
#[component]
pub fn StatsStripGhost(labels: Vec<&'static str>, chips: Vec<&'static str>) -> Element {
    rsx! {
        div { class: "stats-figures", "aria-hidden": "true",
            section { class: "stats-strip",
                for label in labels {
                    div { key: "{label}", class: "stat",
                        span { class: "stat-num",
                            span { class: "skeleton-bar ghost-text", style: "width: 4ch;" }
                        }
                        span { class: "stat-label",
                            span { class: "skeleton-bar ghost-text", style: "width: {label.len()}ch;" }
                        }
                    }
                }
            }
            div { class: "stats-source",
                for words in chips {
                    span { key: "{words}", class: "stat-chip ghost-box", {words} }
                }
            }
        }
    }
}
