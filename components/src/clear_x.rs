//! The × that empties something with no field beside it: a label row's
//! picks, a filter section, a tag chip. It wears the kit's field clear, a
//! plain × in a filled squircle; `ClearWrap` draws the one beside a field.

use dioxus::prelude::*;

/// A clear button; `label` names what it clears, `Clear` by default. The tap
/// and its keys stay with it, so the field or chip it sits in never opens.
#[component]
pub fn ClearX(
    #[props(default = "Clear".to_string(), into)] label: String,
    #[props(default)] class: &'static str,
    onclick: EventHandler<()>,
) -> Element {
    rsx! {
        button {
            r#type: "button",
            class: "input-clear-btn clear-x {class}",
            "aria-label": label,
            onclick: move |evt| {
                evt.stop_propagation();
                onclick.call(());
            },
            onkeydown: move |evt| evt.stop_propagation(),
            "\u{00d7}"
        }
    }
}
