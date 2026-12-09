//! The × that empties something with no field beside it: a label row's
//! picks, a filter section, a tag chip. It wears the kit's field clear, a
//! plain × in a filled squircle; `ClearWrap` draws the one beside a field.

use dioxus::prelude::*;

/// A clear button; `label` names what it clears, `Clear` by default. The tap
/// and its Enter and Space stay with it, so the field or chip it sits in never opens.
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
            // Enter and Space press it without opening the field or chip it sits in; every
            // other key goes on to the page.
            onkeydown: move |evt: KeyboardEvent| {
                if evt.key() == Key::Enter || evt.key() == Key::Character(" ".into()) {
                    evt.stop_propagation();
                }
            },
            "\u{00d7}"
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
    fn a_clear_is_a_button_named_clear() {
        let html = render(|| rsx! { ClearX { onclick: |()| {} } });
        assert!(html.contains(r#"type="button""#), "{html}");
        assert!(html.contains(r#"aria-label="Clear""#), "{html}");
        assert!(html.contains("input-clear-btn clear-x"), "{html}");
    }

    #[test]
    fn a_clear_takes_the_label_passed() {
        let html = render(|| rsx! { ClearX { label: "Clear rarity", onclick: |()| {} } });
        assert!(html.contains(r#"aria-label="Clear rarity""#), "{html}");
    }
}
