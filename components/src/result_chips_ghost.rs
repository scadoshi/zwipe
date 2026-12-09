//! A search's result chips while it runs: chip shapes of varied widths and no words, with the
//! status read out to screen readers only.

use dioxus::prelude::*;

/// Each ghost chip's width in characters: a short, a long and a middling card name.
const WIDTHS: [u8; 3] = [12, 20, 15];

/// Three ghost result chips, each drawn with the search's own chip `class` so it keeps the real
/// chip's padding and height. `status` (the search's Searching line) is read to screen readers in
/// place of the shapes.
#[component]
pub fn ResultChipsGhost(class: &'static str, status: &'static str) -> Element {
    rsx! {
        span { class: "sr-only", role: "status", {status} }
        for (i, chars) in WIDTHS.into_iter().enumerate() {
            span { key: "{i}", class: "{class} ghost-box", "aria-hidden": "true",
                span { style: "display: inline-block; width: {chars}ch;", "\u{a0}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ghost_draws_shapes_and_shows_no_words() {
        fn host() -> Element {
            rsx! { ResultChipsGhost { class: "chip-unselected card-search-chip", status: "Searching…" } }
        }
        let mut dom = VirtualDom::new(host);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert_eq!(
            html.matches(
                r#"class="chip-unselected card-search-chip ghost-box" aria-hidden="true""#
            )
            .count(),
            WIDTHS.len(),
            "{html}"
        );
        assert!(
            html.contains(r#"<span class="sr-only" role="status">Searching…</span>"#),
            "the status is for screen readers only: {html}"
        );
    }
}
