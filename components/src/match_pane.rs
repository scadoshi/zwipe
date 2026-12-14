//! The one look for a list of name matches: raised buttons in a pane that pops out over the page
//! under its field and shifts nothing. Quick add, the filter's pickers (Set, Artist, Type and the
//! rest) and the header search draw their matches with it, on the web and in the app.
//!
//! The host places the pane: it sits under the nearest positioned box, as wide as it, so a host
//! marks the box around its field `position: relative` (or the pane's own class places it). A
//! press in the pane keeps the focus in the field, so the pane stays open while a match is picked.

use dioxus::prelude::*;

/// How far apart the matches ease in, in milliseconds.
const STAGGER_MS: usize = 40;

/// The pane the matches float in. `class` names the host's place for it.
#[component]
pub fn MatchPane(#[props(default)] class: &'static str, children: Element) -> Element {
    rsx! {
        div {
            class: "match-pane {class}",
            onmousedown: move |e| e.prevent_default(),
            {children}
        }
    }
}

/// One match, a raised button named `label`: `lit` while the arrow keys point at it (Enter picks
/// it), `picked` while the field holds it. `index` staggers its entrance after the ones before it.
#[component]
pub fn MatchButton(
    label: String,
    #[props(default)] lit: bool,
    #[props(default)] picked: bool,
    #[props(default)] index: usize,
    on_pick: EventHandler<()>,
) -> Element {
    let class = match (picked, lit) {
        (true, true) => "btn-action match-btn picked lit",
        (true, false) => "btn-action match-btn picked",
        (false, true) => "btn-action match-btn lit",
        (false, false) => "btn-action match-btn",
    };
    let delay = index.saturating_mul(STAGGER_MS);
    rsx! {
        button {
            r#type: "button",
            class,
            "aria-pressed": picked.then_some("true"),
            style: "animation-delay: {delay}ms;",
            onmousedown: move |e| e.prevent_default(),
            onclick: move |_| on_pick.call(()),
            "{label}"
        }
    }
}

/// A line in the pane that is no match, such as No results: muted text, not a button.
#[component]
pub fn MatchNote(children: Element) -> Element {
    rsx! {
        p { class: "match-note", {children} }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_match_is_a_button_and_a_note_is_not() {
        fn app() -> Element {
            rsx! {
                MatchPane {
                    MatchButton { label: "Foundations", lit: true, index: 1, on_pick: |()| {} }
                    MatchNote { "No results" }
                }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains(r#"<button type="button" class="btn-action match-btn lit""#), "{html}");
        assert!(html.contains("animation-delay: 40ms;"), "{html}");
        assert!(html.contains(r#"<p class="match-note">No results</p>"#), "{html}");
    }
}
