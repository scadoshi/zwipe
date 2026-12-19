//! A list of whole cards under a heading: the card page's several cards that share a name, and
//! the card search's results page. Each card is a one-card stack in the deck page's Stacks grid,
//! and a tap opens it. The grid carries [`GRID_ATTR`](crate::deck_cursor::GRID_ATTR), so a page with the keyboard cursor
//! ([`use_card_grid_cursor`](crate::deck_cursor::use_card_grid_cursor)) walks it as laid out.

use std::collections::HashMap;

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_ui::deck_cards::spot::Spot;

use crate::{CardSkeleton, CardStack, ScreenHintButton, StackCard};

/// `cards` under the screen's h1 `title`, its `?` from [`ScreenHint`] after it (none when the screen's title already names them), each calling `on_select` with its printing id and showing
/// the face `faces` holds for it, else its front. `summary` is a plain line over the cards
/// saying what they are, which wraps on a narrow screen. The cards from `dealt_from` on, a next
/// page that just landed, deal in a little apart, each by its place in that page.
#[component]
pub fn CardResultsGrid(
    title: Option<String>,
    #[props(default)] summary: Option<String>,
    cards: Vec<Card>,
    on_select: EventHandler<Uuid>,
    #[props(default)] faces: HashMap<Uuid, usize>,
    #[props(default)] dealt_from: Option<usize>,
) -> Element {
    rsx! {
        if let Some(title) = title {
            header { class: "screen-title",
                h1 { class: "screen-title-text", "{title}" }
                ScreenHintButton {}
            }
        }
        if let Some(summary) = summary {
            p { class: "group-heading card-results-summary", "{summary}" }
        }
        div { class: "deck-stacks card-list-results", "data-cursor-grid": "",
            for (i, listed) in cards.into_iter().enumerate() {
                div {
                    key: "{listed.scryfall_data.id}",
                    class: if dealt(i, dealt_from).is_some() { "card-list-dealt" },
                    style: dealt(i, dealt_from).map(|n| format!("--deal-n: {n}")),
                    CardStack {
                        cards: vec![
                            StackCard {
                                face: faces.get(&listed.scryfall_data.id).copied().unwrap_or(0),
                                card: listed,
                                qty: 1,
                                board: None,
                                starred: false,
                            },
                        ],
                        on_select: move |spot: Spot| on_select.call(spot.card()),
                    }
                }
            }
        }
    }
}

/// Card `i`'s place in the newest page that starts at `from`, while it is one of that page's.
fn dealt(i: usize, from: Option<usize>) -> Option<usize> {
    i.checked_sub(from?)
}

/// How many card ghosts [`CardResultsGridGhost`] lays out: more than the grid has columns at any
/// width, so its one row is always full.
const GHOST_CARDS: usize = 8;

/// How wide the summary line's ghost is, in characters: about `Cards matching` and a short name.
const SUMMARY_GHOST_CHARS: usize = 24;

/// [`CardResultsGrid`] while its cards load: one row of card ghosts in the same grid, as many as
/// it has columns, with no text, so nothing moves when the cards land. When the page knows how
/// many cards are coming, `count` lays out that many instead, every row of them. With `summary`,
/// a ghost line stands in for the summary over them. The screen's own title stands over both.
#[component]
pub fn CardResultsGridGhost(
    #[props(default)] summary: bool,
    #[props(default)] count: Option<usize>,
) -> Element {
    let (ghosts, class) = match count {
        Some(count) => (
            count,
            "deck-stacks card-list-results card-list-ghost card-list-ghost-counted",
        ),
        None => (GHOST_CARDS, "deck-stacks card-list-results card-list-ghost"),
    };
    rsx! {
        if summary {
            p { class: "group-heading card-results-summary",
                span {
                    class: "skeleton-bar ghost-text",
                    style: "width: {SUMMARY_GHOST_CHARS}ch;",
                }
            }
        }
        div {
            class,
            "aria-busy": "true",
            for i in 0..ghosts {
                div { key: "{i}", CardSkeleton {} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deck_cursor::GRID_ATTR;

    #[test]
    fn the_grid_is_marked_for_the_cursor() {
        fn app() -> Element {
            let json = include_str!("../../zwipe-ui/src/test_support/card.json");
            let card: Card = serde_json::from_str(json).expect("the fixture card parses");
            rsx! {
                CardResultsGrid { title: None, cards: vec![card], on_select: |_: Uuid| {} }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let (_, tag) = html
            .split_once(r#"class="deck-stacks card-list-results""#)
            .expect("the results grid");
        let (tag, _) = tag.split_once('>').expect("its tag");
        assert!(
            tag.contains(&format!(r#"{GRID_ATTR}="""#)),
            "the results grid carries the cursor's grid mark: {tag}"
        );
    }

    #[test]
    fn the_summary_is_a_plain_line_over_the_cards_never_a_heading() {
        fn app() -> Element {
            let json = include_str!("../../zwipe-ui/src/test_support/card.json");
            let card: Card = serde_json::from_str(json).expect("the fixture card parses");
            rsx! {
                CardResultsGrid {
                    title: None,
                    summary: "Cards matching \u{201c}sol\u{201d}".to_owned(),
                    cards: vec![card],
                    on_select: |_: Uuid| {},
                }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let line = html
            .find(r#"<p class="group-heading card-results-summary">Cards matching"#)
            .expect("the summary line");
        let grid = html.find("card-list-results").expect("the results grid");
        assert!(line < grid, "the line sits over the cards: {html}");
        assert!(!html.contains("<h1"), "{html}");
    }
}
