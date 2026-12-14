//! A list a filter emptied, with the way back to everything.

use dioxus::prelude::*;
use orangui::{Button, ButtonVariant};

/// The clear button's label when a filter emptied the list.
pub const CLEAR_FILTERS: &str = "Clear filters";

/// `message` as a muted centered line with a button under it labeled `clear`
/// ([`CLEAR_FILTERS`] by default), which calls `on_clear`. `class` joins the
/// block's own classes, for a host's spacing.
#[component]
pub fn NoMatch(
    message: String,
    on_clear: EventHandler<()>,
    #[props(default = CLEAR_FILTERS)] clear: &'static str,
    #[props(default)] class: &'static str,
) -> Element {
    rsx! {
        div { class: "message-empty load-failed no-match {class}",
            span { class: "no-match-line", {message} }
            Button {
                variant: ButtonVariant::Action,
                class: "load-failed-retry",
                onclick: move |_| on_clear.call(()),
                {clear}
            }
        }
    }
}
