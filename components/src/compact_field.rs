//! A small field on its label's row: the label, then the box with its clear button. The shape of
//! every search and Quick add box in a compact row or a drawer.

use dioxus::prelude::*;

use crate::ClearWrap;

/// The label and the field `id`, for a row the caller lays out: `label` names the box, which is
/// empty until typed in, and the `×` beside it calls `on_clear`. `aria_label` is what a screen
/// reader calls the field where the short label alone does not say. Each edit goes to `on_input`,
/// and the field's keys and focus to `on_key` and `on_focus`.
///
/// The box takes `value` when it changes other than by typing. With `unbound` it never does: the
/// page writes the field itself, and `value` only says whether the `×` shows. `class` replaces
/// the box's classes.
/// Sets the text of the field with id `id` to the text the app sends next, unless it holds it.
/// It waits at the script's top level: the app closes an eval's channel once the script returns.
pub(crate) fn write_field_js(id: &str) -> String {
    format!(
        "const text = await dioxus.recv(); const el = document.getElementById({id:?}); if (el && el.value !== text) el.value = text;"
    )
}

#[component]
pub fn CompactField(
    #[props(into)] id: String,
    label: &'static str,
    #[props(default)] aria_label: Option<&'static str>,
    value: String,
    #[props(default)] unbound: bool,
    on_input: EventHandler<String>,
    on_clear: EventHandler<()>,
    #[props(default)] clear_label: Option<String>,
    #[props(default)] on_key: Option<EventHandler<KeyboardEvent>>,
    #[props(default)] on_focus: Option<EventHandler<FocusEvent>>,
    #[props(default = "input input-compact")] class: &'static str,
) -> Element {
    let filled = !value.is_empty();
    let for_id = id.clone();
    // The field's text is the DOM's: no draw writes it, so a draw of an older value can't take
    // keys back out of it while the app's renderer lags the typist. `shown` is the text the field
    // holds as far as this knows, and a bound field is written only when `value` moves away from
    // it another way (a clear, an add that empties it, an opening with text).
    let mut shown = use_signal(String::new);
    let write_id = id.clone();
    use_effect(use_reactive!(|value, unbound| {
        if !unbound && *shown.peek() != value {
            shown.set(value.clone());
            let field = document::eval(&write_field_js(&write_id));
            let _ = field.send(value);
        }
    }));
    rsx! {
        label { class: "chip-row-label", r#for: for_id, {label} }
        ClearWrap { filled, on_clear, label: clear_label,
            input {
                class,
                id,
                r#type: "text",
                "aria-label": aria_label,
                autocapitalize: "none",
                autocorrect: "off",
                spellcheck: "false",
                oninput: move |event| {
                    let typed = event.value();
                    shown.set(typed.clone());
                    on_input.call(typed);
                },
                onkeydown: move |event| {
                    if let Some(on_key) = on_key {
                        on_key.call(event);
                    }
                },
                onfocus: move |event| {
                    if let Some(on_focus) = on_focus {
                        on_focus.call(event);
                    }
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_label_names_an_empty_box_with_no_placeholder() {
        fn app() -> Element {
            rsx! {
                CompactField { id: "q", label: "Search", aria_label: "Search sets", value: "", on_input: |_| {}, on_clear: |()| {} }
            }
        }
        let html = render(app);
        assert!(
            html.contains(r#"<label class="chip-row-label" for="q">Search</label>"#),
            "{html}"
        );
        assert!(html.contains(r#"aria-label="Search sets""#), "{html}");
        assert!(!html.contains("placeholder"), "{html}");
        assert!(!html.contains("has-text"), "{html}");
    }

    #[test]
    fn an_unbound_field_carries_no_value_and_still_shows_its_clear() {
        fn app() -> Element {
            rsx! {
                CompactField { id: "q", label: "Search", value: "elf", unbound: true, on_input: |_| {}, on_clear: |()| {} }
            }
        }
        let html = render(app);
        assert!(!html.contains("value="), "{html}");
        assert!(html.contains("input-clear-wrap has-text"), "{html}");
    }
}
