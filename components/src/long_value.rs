//! A value that can run longer than its row: cut short on one line, and
//! opened in place by a tap.

use dioxus::prelude::*;

/// Shows `text` on one line, ending in an ellipsis where it runs out of
/// room. A tap opens it to its full length, wrapping as it needs, and
/// another folds it again, so a cut value is never out of reach.
///
/// The text is drawn twice, once cut and once whole, each in a row that
/// eases between its height and none, so the change of height animates
/// without measuring the text. Only the whole copy is read out.
#[component]
pub fn LongValue(text: String) -> Element {
    let mut open = use_signal(|| false);
    rsx! {
        span {
            class: if open() { "long-value open" } else { "long-value" },
            role: "button",
            tabindex: "0",
            "aria-expanded": "{open}",
            onclick: move |_| open.toggle(),
            onkeydown: move |event| {
                if event.key() == Key::Enter {
                    open.toggle();
                }
            },
            span { class: "long-value-cut", "aria-hidden": "true",
                span { {text.clone()} }
            }
            span { class: "long-value-full",
                span { {text} }
            }
        }
    }
}
