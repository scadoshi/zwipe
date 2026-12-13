//! The decks list with no deck in it: what the page is for and the way to start.

use dioxus::prelude::*;
use zwipe_ui::screens::deck_list;

use crate::Button;

/// The decks list's empty state: its title, one line and a Create deck button, centered where
/// the list would be.
#[component]
pub fn DeckListEmpty(on_create: EventHandler<()>) -> Element {
    rsx! {
        div { class: "deck-list-empty content-enter",
            h2 { class: "deck-list-empty-title", {deck_list::NO_DECKS} }
            p { class: "deck-list-empty-line", {deck_list::NO_DECKS_LINE} }
            Button { onclick: move |_| on_create.call(()), {deck_list::CREATE_DECK} }
        }
    }
}
