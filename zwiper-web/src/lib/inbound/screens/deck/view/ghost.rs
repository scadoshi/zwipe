//! The deck page's foot while the deck loads, in the loaded page's own
//! elements. Nothing in them works.

use dioxus::prelude::*;

/// The wide page's foot: Data in the left column, the Danger zone beside it.
#[component]
pub fn DeckFootGhost() -> Element {
    rsx! {
        div { class: "web-column", components::DataGhost {} }
        components::DangerGhost {}
    }
}
