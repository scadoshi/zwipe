//! The pane the sign-in screens sit in: centered over the card drift.

use components::CardDrift;
use dioxus::prelude::*;

/// `children` in a floating pane under the screen's h1, over the drift.
#[component]
pub fn AuthPane(title: String, children: Element) -> Element {
    rsx! {
        CardDrift {}
        div { class: "screen-content content-enter auth-stage",
            div { class: "auth-pane",
                h1 { class: "screen-title-text", "{title}" }
                {children}
            }
        }
    }
}
