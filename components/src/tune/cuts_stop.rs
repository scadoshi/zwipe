//! A stop or the end of Cuts, in the card's place.

use dioxus::prelude::*;

/// A stop or the end in the card's place: `heading`, and one button that calls `on_action`.
#[component]
pub fn CutsStop(heading: String, action: &'static str, on_action: EventHandler<()>) -> Element {
    rsx! {
        div { class: "cuts-stop",
            h2 { "{heading}" }
            button {
                r#type: "button",
                class: "btn",
                onclick: move |_| on_action.call(()),
                {action}
            }
        }
    }
}
