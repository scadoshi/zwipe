//! A deck's foot, the same for the owner's deck and a shared deck: Warnings and Data beside the
//! owner's Danger zone. A shared deck passes no warning actions, so its warnings read only, and
//! its Data offers Export alone.

use dioxus::prelude::*;
use zwipe_core::domain::deck::DeckWarning;

use super::ghost::DeckFootGhost;
use super::sections::{UnpricedEntry, WarningActions, WarningsBody, warnings_count};

/// Whether the deck has had warnings this visit: true from the first render with any, and kept
/// after a fix clears the last one.
fn use_warned(any: bool) -> bool {
    let mut warned = use_signal(|| any);
    use_effect(use_reactive!(|any| {
        if any {
            warned.set(true);
        }
    }));
    warned() || any
}

/// The wide page's foot: Warnings (with the owner's fixes) and the Data panel in a column, then
/// the owner's Danger zone beside it. Until the deck is `loaded` it draws its ghost.
#[component]
pub(crate) fn DeckFoot(
    loaded: bool,
    warnings: Vec<DeckWarning>,
    actions: Option<WarningActions>,
    #[props(default)] unpriced: Option<UnpricedEntry>,
    data: Element,
    #[props(default)] danger: Option<Element>,
) -> Element {
    let count = warnings_count(&warnings, unpriced.as_ref());
    let warned = use_warned(count > 0);
    if !loaded {
        return rsx! {
            DeckFootGhost {}
        };
    }
    rsx! {
        div { class: "web-column",
            if warned {
                div { class: "web-section open warn web-deck-warnings", "data-settle-key": "warnings",
                    div { class: "web-section-head",
                        div { class: "web-section-title",
                            span { class: "settings-list-title", "Warnings" }
                            span { class: "web-section-badge", "{count}" }
                        }
                    }
                    hr { class: "web-section-rule" }
                    WarningsBody { warnings, actions, unpriced }
                }
            }
            {data}
        }
        {danger}
    }
}
