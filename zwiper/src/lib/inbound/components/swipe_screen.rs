//! A swipe screen's body, one build for every swipe screen in the app: deck Add and Remove, a
//! set's and the search results' swipe, the commander swipes and a tag's examples. Each draws its
//! top row (From and its sources, or only the last swipe's words) and the card under it in the
//! same boxes, so the card stands at one size and place on all of them and none can drift.

use dioxus::prelude::*;

/// A swipe screen's body: `top`, the screen's top row ([`components::FromRow`] or
/// [`components::LastRow`]), then `card`, the stack or the ghost in its place, filling the rest.
#[component]
pub(crate) fn SwipeScreenBody(top: Element, card: Element) -> Element {
    rsx! {
        div { class: "screen-content card-swipe content-enter",
            {top}
            div { class: "form-container", {card} }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_top_row_leads_and_the_card_fills_the_column_under_it() {
        fn app() -> Element {
            rsx! {
                SwipeScreenBody {
                    top: rsx! { div { class: "top" } },
                    card: rsx! { div { class: "card" } },
                }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert_eq!(
            html,
            r#"<div class="screen-content card-swipe content-enter"><div class="top"></div><div class="form-container"><div class="card"></div></div></div>"#
        );
    }
}
