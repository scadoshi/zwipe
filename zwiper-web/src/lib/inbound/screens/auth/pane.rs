//! The pane the sign-in screens sit in: centered over the opening's card sphere.

use components::use_title_in_header;
use dioxus::prelude::*;

/// `children` in a floating pane under the screen's h1, over the sphere, which the frame above
/// keeps mounted. Where the header carries the title the pane starts with `children`.
#[component]
pub fn AuthPane(title: String, children: Element) -> Element {
    let in_header = use_title_in_header();
    rsx! {
        div { class: "screen-content content-enter auth-stage",
            div { class: "auth-pane",
                if !in_header {
                    h1 { class: "screen-title-text", "{title}" }
                }
                {children}
            }
        }
    }
}
