//! The deck form's name box.

use dioxus::prelude::*;
use zwipe_core::domain::deck::deck_name;

use crate::ClearWrap;
use crate::compact_field::write_field_js;

/// The id the name box and its label share.
pub(super) const ID: &str = "deck_name";

/// The name box, its `×` and its error line, bound to `name`.
///
/// The box's text is the DOM's, as a [`CompactField`](crate::CompactField)'s is: it opens on
/// `name` and is written again only when `name` moves another way than typing (the `×`, a deck
/// that arrives late), so a draw of an older name can't take keys back out of it while the app's
/// renderer lags the typist.
#[component]
pub(super) fn NameField(mut name: Signal<String>, error: Option<String>) -> Element {
    let opening = use_hook(|| name.peek().clone());
    let mut shown = use_signal(|| opening.clone());
    use_effect(move || {
        let value = name();
        if *shown.peek() != value {
            shown.set(value.clone());
            let field = document::eval(&write_field_js(ID));
            let _ = field.send(value);
        }
    });
    rsx! {
        ClearWrap {
            filled: !name.read().is_empty(),
            on_clear: move |()| name.set(String::new()),
            input {
                class: if error.is_some() { "input input-error" } else { "input" },
                id: ID,
                r#type: "text",
                maxlength: deck_name::MAX_LENGTH.to_string(),
                initial_value: "{opening}",
                autocapitalize: "none",
                autocorrect: "off",
                spellcheck: "false",
                oninput: move |event| {
                    let typed = event.value();
                    shown.set(typed.clone());
                    name.set(typed);
                },
            }
        }
        if let Some(error) = error {
            div { class: "message-error", "{error}" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draw_never_writes_the_box_s_text() {
        fn app() -> Element {
            let name = use_signal(|| "Elves".to_owned());
            rsx! {
                NameField { name, error: "Required" }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(!html.contains(r#" value=""#), "{html}");
        assert!(html.contains(r#"initial_value="Elves""#), "{html}");
        assert!(html.contains(r#"class="input input-error""#), "{html}");
        assert!(
            html.contains(r#"<div class="message-error">Required</div>"#),
            "{html}"
        );
    }
}
