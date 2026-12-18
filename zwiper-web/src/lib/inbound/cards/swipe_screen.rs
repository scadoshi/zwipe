//! A swipe screen's body, one build for every swipe screen on the web: deck Add and Remove, a
//! set's and the search results' swipe, and the commander swipes. Each draws its top row (From and
//! its sources, or only the last swipe's words), the card under it, its side panels and its bottom
//! row of docks in the same boxes, so the card stands at one size and place on all of them and
//! none can drift.
//!
//! The boxes live in the stylesheets' swipe screen rules on `.web-cards-swipe.card-swipe`; a screen
//! adds a class only for what is its own (the commander overlay's fly-off clip), never the card's
//! size or place.

use dioxus::prelude::*;

/// The classes every swipe screen's body carries.
pub const BODY_CLASS: &str = "screen-content card-swipe content-enter web-cards-swipe";

/// A swipe screen's body: `top`, the screen's top row ([`components::FromRow`] or
/// [`components::LastRow`]), then `card`, the stack or the ghost in its place, in the card column,
/// then `children`, the side panels. `class` adds the screen's own class to the body. With
/// `focusable` the card column takes the focus a pile hands it as it opens.
#[component]
pub fn SwipeScreenBody(
    #[props(default)] class: Option<&'static str>,
    #[props(default)] focusable: bool,
    top: Element,
    card: Element,
    children: Element,
) -> Element {
    let body = class.map_or_else(
        || BODY_CLASS.to_owned(),
        |own| format!("{BODY_CLASS} {own}"),
    );
    rsx! {
        div { class: body,
            div { class: "web-cards-swipe-main", tabindex: focusable.then_some("-1"),
                div { class: "form-container",
                    {top}
                    {card}
                }
            }
            {children}
        }
    }
}

/// A swipe screen's bottom row, holding its docks at the window's bottom right on every swipe
/// screen alike, so the body under it keeps the same room for them.
#[component]
pub fn SwipeBottomRow(children: Element) -> Element {
    rsx! {
        div { class: "swipe-bottom-row", {children} }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(class: Option<&'static str>) -> String {
        fn app(class: Option<&'static str>) -> Element {
            rsx! {
                SwipeScreenBody {
                    class,
                    top: rsx! { div { class: "top" } },
                    card: rsx! { div { class: "card" } },
                    aside { class: "panel" }
                }
            }
        }
        let mut dom = VirtualDom::new_with_props(app, class);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_top_row_leads_the_card_column_and_the_panels_follow_it() {
        let html = render(None);
        assert!(
            html.starts_with(&format!(
                r#"<div class="{BODY_CLASS}"><div class="web-cards-swipe-main"><div class="form-container"><div class="top"></div><div class="card"></div></div></div><aside class="panel">"#
            )),
            "{html}"
        );
    }

    #[test]
    fn a_screen_s_own_class_follows_the_shared_ones() {
        let html = render(Some("web-swipe-select-body"));
        assert!(
            html.contains(&format!(r#"class="{BODY_CLASS} web-swipe-select-body""#)),
            "{html}"
        );
    }
}
