//! The line Playstyle's Colors section shows in place of its bars before any deck has a card.

use dioxus::prelude::*;

/// The line before any deck has a card.
const NO_PLAY_STYLE: &str = "Your playstyle shows here";

/// What the Colors bars show in their place before any deck has a card.
#[component]
pub fn ColorsEmpty() -> Element {
    rsx! {
        div { class: "message-empty home-colors-line", {NO_PLAY_STYLE} }
    }
}
