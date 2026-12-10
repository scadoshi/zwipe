//! The deck page's foot while the deck loads, in the loaded page's own
//! elements. Nothing in them works.

use dioxus::prelude::*;

/// The wide page's foot: Data in the left column.
#[component]
pub fn DeckFootGhost() -> Element {
    rsx! {
        div { class: "web-column", components::DataGhost {} }
    }
}
