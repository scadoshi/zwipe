//! A deck's Warnings panel, the same for the owner's deck and a shared deck. A shared deck passes
//! no warning actions, so its warnings read only.

use std::collections::HashSet;

use components::DeckFold;
use dioxus::prelude::*;
use zwipe_core::domain::deck::DeckWarning;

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

/// Warnings, with the owner's fixes, once the deck is `loaded` and has had a warning this visit;
/// nothing otherwise.
#[component]
pub(crate) fn DeckWarnings(
    loaded: bool,
    warnings: Vec<DeckWarning>,
    actions: Option<WarningActions>,
    #[props(default)] unpriced: Option<UnpricedEntry>,
) -> Element {
    let count = warnings_count(&warnings, unpriced.as_ref());
    let warned = use_warned(count > 0);
    let folded: Signal<HashSet<String>> = components::use_kept("deck foot folded", HashSet::new);
    if !loaded || !warned {
        return rsx! {};
    }
    rsx! {
        DeckFold { fold_key: "Warnings", title: "Warnings ({count})", folded,
            WarningsBody { warnings, actions, unpriced }
        }
    }
}
