//! A chip while its screen loads, in the live chip's box.

use dioxus::prelude::*;

/// A chip while its screen loads, such as Remove's board chip: the live chip's box around
/// `label`, in the selected chip's color when `selected`, drawn invisible and out of reach.
#[component]
pub fn ChipGhost(label: String, #[props(default)] selected: bool) -> Element {
    rsx! {
        button {
            r#type: "button",
            class: if selected { "chip selected ghost-box" } else { "chip ghost-box" },
            tabindex: "-1",
            "aria-hidden": "true",
            span { {label} }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(component: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(component);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn a_chip_ghost_is_out_of_reach() {
        fn selected() -> Element {
            rsx! { ChipGhost { label: "Deck", selected: true } }
        }
        let html = render(selected);
        assert!(html.contains("chip selected ghost-box"), "{html}");
        assert!(html.contains("tabindex=\"-1\""), "{html}");
    }
}
