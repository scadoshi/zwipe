//! Decks' Create deck button, after the page title's `?` where the page draws the title, as
//! Home's Recent decks heads its Create deck (`.home-section-head`). Where the top bar carries
//! the title, Decks starts a deck from the dock's `+` instead.

use dioxus::prelude::*;
use orangui::{Button, ButtonVariant};
use zwipe_ui::screens::deck_list::CREATE_DECK;

/// Create deck, a ghost of itself while the list loads. `on_create` runs the create gate.
#[component]
pub fn CreateDeckButton(loading: bool, on_create: EventHandler) -> Element {
    rsx! {
        if loading {
            span { class: "btn-action ghost-box", "aria-hidden": "true", {CREATE_DECK} }
        } else {
            Button { variant: ButtonVariant::Action, onclick: move |_| on_create.call(()), {CREATE_DECK} }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(loading: bool) -> String {
        let mut dom = VirtualDom::new_with_props(
            |loading: bool| rsx! { CreateDeckButton { loading, on_create: |()| {} } },
            loading,
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_button_reads_create_deck() {
        let html = render(false);
        assert!(html.contains("Create deck</button>"), "{html}");
    }

    #[test]
    fn while_loading_the_button_is_a_ghost() {
        let html = render(true);
        assert!(html.contains("ghost-box"), "{html}");
        assert!(!html.contains("<button"), "{html}");
    }
}
