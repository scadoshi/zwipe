//! A small field on its label's row: the label, then the box with its clear button. The shape of
//! every search and Quick add box in a compact row or a drawer.

use dioxus::prelude::*;

use crate::ClearWrap;

/// The label and the field `id`, for a row the caller lays out: `label` names the box, which is
/// empty until typed in, and the `×` beside it calls `on_clear`. `aria_label` is what a screen
/// reader calls the field where the short label alone does not say. Each edit goes to `on_input`,
/// and the field's keys and focus to `on_key` and `on_focus`.
///
/// The box draws `value`. With `unbound` it does not: the field's text is the page's own, and
/// `value` only says whether the `×` shows. `class` replaces the box's classes.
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
    // An unbound box carries no value attribute at all. A bound one writes it only when `value`
    // changes: written on every draw, a draw for anything else (results landing) would put back
    // an older value over keys typed since, as the app's renderer lags the typist.
    let bound = if unbound {
        Vec::new()
    } else {
        vec![Attribute::new("value", value, None, /* volatile */ false)]
    };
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
                oninput: move |event| on_input.call(event.value()),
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
                ..bound,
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
        assert!(html.contains(r#"<label class="chip-row-label" for="q">Search</label>"#), "{html}");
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
