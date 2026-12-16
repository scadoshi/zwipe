//! Decks' Create deck: the button beside the page's title on a wide window, and on its own as
//! the section head over the list where the title sits in the top bar, both as Home's Recent
//! decks heads its Create deck (`.home-section-head`).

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

/// [`CreateDeckButton`] as the head over the list, for a layout whose title is not on the page.
#[component]
pub fn CreateDeckHead(loading: bool, on_create: EventHandler) -> Element {
    rsx! {
        div { class: "home-section-head deck-list-create",
            CreateDeckButton { loading, on_create }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(loading: bool) -> String {
        let mut dom = VirtualDom::new_with_props(
            |loading: bool| rsx! { CreateDeckHead { loading, on_create: |()| {} } },
            loading,
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_head_holds_create_deck_as_home_heads_its_recent_decks() {
        let html = render(false);
        assert!(html.contains(r#"class="home-section-head deck-list-create""#), "{html}");
        assert!(html.contains("Create deck</button>"), "{html}");
    }

    #[test]
    fn while_loading_the_button_is_a_ghost() {
        let html = render(true);
        assert!(html.contains("ghost-box"), "{html}");
        assert!(!html.contains("<button"), "{html}");
    }
}
