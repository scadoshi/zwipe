//! A value that can run longer than its row: cut short on one line, and
//! opened in place by a tap.

use std::rc::Rc;

use dioxus::prelude::*;

/// Shows `text` on one line, ending in an ellipsis where it runs out of
/// room. A tap opens it to its full length, wrapping as it needs, and
/// another folds it again, so a cut value is never out of reach. A value
/// that fits its line has nothing to open, so it is plain text: no pointer,
/// no tab stop and no button role.
///
/// The text is drawn twice, once cut and once whole, each in a row that
/// eases between its height and none, so the change of height animates
/// without measuring the text. Only the whole copy is read out. The cut
/// line is measured when it mounts and whenever its size changes.
#[component]
pub fn LongValue(text: String) -> Element {
    let mut open = use_signal(|| false);
    // Until the line is measured the value counts as cut, so it can always be opened.
    let mut cut = use_signal(|| true);
    let mut line = use_signal(|| None::<Rc<MountedData>>);
    let measure = move || async move {
        let Some(el) = line.peek().clone() else {
            return;
        };
        if let (Ok(scroll), Ok(rect)) = (el.get_scroll_size().await, el.get_client_rect().await) {
            let overflows = scroll.width > rect.width() + 0.5;
            if *cut.peek() != overflows {
                cut.set(overflows);
            }
            if !overflows && *open.peek() {
                open.set(false);
            }
        }
    };
    let can_open = cut();
    let class = match (can_open, open()) {
        (true, true) => "long-value long-value-opens open",
        (true, false) => "long-value long-value-opens",
        (false, _) => "long-value",
    };
    rsx! {
        span {
            class,
            role: can_open.then_some("button"),
            tabindex: can_open.then_some("0"),
            "aria-expanded": can_open.then(|| open().to_string()),
            onclick: move |_| {
                if cut() {
                    open.toggle();
                }
            },
            onkeydown: move |event| {
                if cut() && event.key() == Key::Enter {
                    open.toggle();
                }
            },
            span { class: "long-value-cut", "aria-hidden": "true",
                span {
                    onmounted: move |event| async move {
                        line.set(Some(event.data()));
                        measure().await;
                    },
                    onresize: move |_| async move { measure().await },
                    {text.clone()}
                }
            }
            span { class: "long-value-full",
                span { {text} }
            }
        }
    }
}
