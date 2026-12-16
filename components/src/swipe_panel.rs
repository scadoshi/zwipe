//! The side panels of a wide swipe screen, one build for every one of them (Add, Remove, the
//! commander and set swipes, search swipe and zwipe.net's demo): a tinted column beside the card
//! whose head stays pinned under a rule while the rest scrolls, fading at its bottom edge only
//! while content is hidden past it.
//!
//! The panel's look, width and scroll live in the screens sheet's Swipe panels section; a host
//! sets only where the panel stands (its top, its bottom and whether it is fixed to the window).
//! The pinned head is the content's own: the Deck drawer's title and targets on the left, the card
//! details' name and cost on the right.

use dioxus::prelude::*;

/// Which side of the card a [`SwipePanel`] stands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelSide {
    /// The deck's panel, from the stats column's width up.
    Left,
    /// The card's details, on every wide window.
    Right,
}

impl PanelSide {
    /// The panel's side class.
    const fn class(self) -> &'static str {
        match self {
            Self::Left => "swipe-panel swipe-panel-left",
            Self::Right => "swipe-panel swipe-panel-right",
        }
    }
}

/// A swipe screen's side panel holding `children`, which scroll inside it. `hidden` keeps the
/// panel's place unseen and out of the accessibility tree, for a pile that has run out.
#[component]
pub fn SwipePanel(side: PanelSide, #[props(default)] hidden: bool, children: Element) -> Element {
    rsx! {
        aside {
            class: side.class(),
            style: hidden.then_some("visibility: hidden;"),
            "aria-hidden": hidden.then_some("true"),
            div { class: "swipe-panel-scroll", {children} }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render((side, hidden): (PanelSide, bool)) -> String {
        fn app((side, hidden): (PanelSide, bool)) -> Element {
            rsx! {
                SwipePanel { side, hidden, p { "body" } }
            }
        }
        let mut dom = VirtualDom::new_with_props(app, (side, hidden));
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_content_scrolls_inside_the_side_s_panel() {
        let html = render((PanelSide::Left, false));
        assert!(
            html.contains(r#"<aside class="swipe-panel swipe-panel-left"><div class="swipe-panel-scroll"><p>body</p>"#),
            "{html}"
        );
        assert!(!html.contains("aria-hidden"), "{html}");
    }

    #[test]
    fn a_hidden_panel_keeps_its_place_unseen() {
        let html = render((PanelSide::Right, true));
        assert!(html.contains("swipe-panel-right"), "{html}");
        assert!(html.contains("visibility: hidden;"), "{html}");
        assert!(html.contains(r#"aria-hidden="true""#), "{html}");
    }
}
