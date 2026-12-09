//! The pane the sign-in screens sit in: centered over the opening's card sphere.

use dioxus::prelude::*;

/// `children` in a floating pane under the screen's h1, over the sphere, which the frame above keeps mounted.
#[component]
pub fn AuthPane(title: String, children: Element) -> Element {
    rsx! {
        div { class: "screen-content content-enter auth-stage",
            div { class: "auth-pane",
                h1 { class: "screen-title-text", "{title}" }
                {children}
            }
        }
    }
}
