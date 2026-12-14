//! Playstyle with no deck to read from: what the page shows and the way to start.

use dioxus::prelude::*;
use zwipe_ui::screens::playstyle;

use crate::Button;

/// Playstyle's empty state: its title, one line and a Create deck button, centered where the
/// sections would be, as the decks list's empty state is.
#[component]
pub fn PlaystyleEmpty(on_create: EventHandler<()>) -> Element {
    rsx! {
        div { class: "deck-list-empty content-enter",
            h2 { class: "deck-list-empty-title", {playstyle::COLD_START} }
            p { class: "deck-list-empty-line", {playstyle::COLD_START_LINE} }
            Button { onclick: move |_| on_create.call(()), {playstyle::CREATE_DECK} }
        }
    }
}
