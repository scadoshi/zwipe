//! A [`crate::StatsStrip`] while its figures load: each figure and its label a ghost bar in the
//! element that holds it, and the note under them a ghost bar as long as its words, so the
//! strip lands at its size with no number shown before the real ones.

use dioxus::prelude::*;

/// The strip's ghost: a figure per label in `labels`, then a bar as long as `note`.
#[component]
pub fn StatsStripGhost(labels: Vec<&'static str>, note: String) -> Element {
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
                span { class: "stats-note",
                    span { class: "skeleton-bar ghost-text", style: "width: {note.chars().count()}ch;" }
                }
            }
        }
    }
}
