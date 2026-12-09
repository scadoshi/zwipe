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

/// `cards` under the heading `title` (none when the page's header already names them), each calling `on_select` with its printing id and showing
/// the face `faces` holds for it, else its front. The cards from `dealt_from` on, a next page
/// that just landed, deal in a little apart, each by its place in that page.
#[component]
pub fn CardResultsGrid(
    title: Option<String>,
    cards: Vec<Card>,
    on_select: EventHandler<Uuid>,
    #[props(default)] faces: HashMap<Uuid, usize>,
    #[props(default)] dealt_from: Option<usize>,
) -> Element {
    rsx! {
        if let Some(title) = title {
            div { class: "with-hint",
                h1 { class: "card-list-title",
                    span { class: "chip-note", "{title}" }
                }
                ScreenHintButton {}
            }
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

/// How many card ghosts [`CardResultsGridGhost`] draws: one row on a wide window, two on a phone.
const GHOST_CARDS: usize = 4;

/// [`CardResultsGrid`] while its cards load: a ghost of the heading, while `titled`, over card
/// ghosts in the same grid, with no text, so nothing moves when the cards land.
#[component]
pub fn CardResultsGridGhost(#[props(default = true)] titled: bool) -> Element {
    rsx! {
        if titled {
            div { class: "skeleton-bar card-list-title-ghost", "aria-hidden": "true" }
        }
        div { class: "deck-stacks card-list-results", "aria-busy": "true",
            for i in 0..GHOST_CARDS {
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
}
