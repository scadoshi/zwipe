//! A set's page bodies, shared by both clients over the `set_cards` model: the grid with its paging, ghost, failure and empty lines, and the swipe pile's states around the client's own stack.

use std::collections::HashMap;

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_ui::screens::set_cards::{self, Action, Status};
use zwipe_ui::stack::browse::Pile;

use crate::list_end::{ListEnd, NextPageOnEnd};
use crate::{CardResultsGrid, CardResultsGridGhost, LoadFailed, NoMatch, ScreenLoadFailed};

/// The set page's grid for `status`: the cards in the results grid, paging at its end while `has_more`, or ending on the failed page's line with Retry when `page_failed`; the ghost; the failure with Retry; or `message` in `message_class`, the client's line class, with a Clear filters button calling `on_clear` when a filter emptied the page. Each card shows the face `faces` holds for it, else its front. Every tap goes to `on_action`.
#[component]
pub fn SetCardsGrid(
    status: Status,
    cards: Vec<Card>,
    dealt_from: Option<usize>,
    has_more: bool,
    page_failed: bool,
    message: Option<&'static str>,
    message_class: &'static str,
    on_action: EventHandler<Action>,
    on_clear: EventHandler<()>,
    #[props(default)] faces: HashMap<Uuid, usize>,
    /// How many cards the first page holds, when known, for the ghost to lay out.
    #[props(default)]
    ghosts: Option<usize>,
) -> Element {
    match status {
        Status::Loaded => rsx! {
            NextPageOnEnd { on_end: move |()| on_action.call(Action::LoadMore) }
            CardResultsGrid {
                cards,
                faces,
                on_select: move |id: Uuid| on_action.call(Action::Pick(id)),
                dealt_from,
            }
            if page_failed {
                LoadFailed {
                    message: set_cards::MORE_FAILED,
                    on_retry: move |()| on_action.call(Action::Retry),
                }
            } else if has_more {
                ListEnd {}
            }
        },
        Status::Loading => rsx! { CardResultsGridGhost { count: ghosts } },
        Status::Failed => rsx! {
            ScreenLoadFailed {
                message: set_cards::LOAD_FAILED,
                on_retry: move |()| on_action.call(Action::Retry),
            }
        },
        Status::Empty if message == Some(set_cards::NO_MATCH) => rsx! {
            NoMatch { message: set_cards::NO_MATCH, on_clear: move |()| on_clear.call(()) }
        },
        Status::Unknown | Status::Empty => rsx! {
            p { class: message_class,
                span { class: "set-note", {message.unwrap_or(set_cards::EMPTY)} }
            }
        },
    }
}

/// How far down, in px, a pull on the end of a pile goes before it is a swipe down.
const BACK_PULL_PX: f64 = 60.0;

/// The end of a swipe pile, its ghost card in `children`: a pull down on it calls `on_back`, as a
/// swipe down on a card does. A set's pile and Add's end on it.
#[component]
pub fn PileEnd(on_back: EventHandler<()>, children: Element) -> Element {
    let mut from: Signal<Option<(f64, f64)>> = use_signal(|| None);
    rsx! {
        div {
            class: "pile-end",
            style: "display: flex; flex-direction: column; flex: 1; min-height: 0; width: 100%; touch-action: none;",
            onpointerdown: move |e: Event<PointerData>| {
                let p = e.client_coordinates();
                from.set(Some((p.x, p.y)));
            },
            onpointerup: move |e: Event<PointerData>| {
                let Some(start) = from.take() else {
                    return;
                };
                let p = e.client_coordinates();
                if pulled_back(start, (p.x, p.y)) {
                    on_back.call(());
                }
            },
            onpointercancel: move |_| from.set(None),
            {children}
        }
    }
}

/// Whether a press from `from` let go at `to` is a pull down: far enough, and more down than
/// across.
fn pulled_back(from: (f64, f64), to: (f64, f64)) -> bool {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    dy >= BACK_PULL_PX && dy.abs() > dx.abs()
}

/// A browse pile for `pile` (a set's swipe mode, the card search results'): `stack` (the client's swipe stack) while cards show, `loading` while they load, `end` (the client's ghost card, saying the pile is done) past the last card, where a pull down calls `on_back_one` as a swipe down on a card does, `failed` with Retry calling `on_retry` when the next page failed, or `message` when there is no card at all.
#[component]
pub fn SwipePile(
    pile: Pile,
    message: &'static str,
    failed: &'static str,
    stack: Element,
    loading: Element,
    end: Element,
    on_back_one: EventHandler<()>,
    on_retry: EventHandler<()>,
) -> Element {
    match pile {
        Pile::Showing => stack,
        Pile::Loading => loading,
        Pile::End => rsx! {
            PileEnd { on_back: move |()| on_back_one.call(()), {end} }
        },
        Pile::Failed => rsx! {
            ScreenLoadFailed { message: failed, on_retry: move |()| on_retry.call(()) }
        },
        Pile::Empty => rsx! {
            div { class: "dict-empty",
                span { class: "set-note", {message} }
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pull_down_far_enough_goes_back() {
        assert!(pulled_back((100.0, 100.0), (110.0, 170.0)));
        assert!(!pulled_back((100.0, 100.0), (100.0, 150.0)), "too short");
        assert!(
            !pulled_back((100.0, 100.0), (200.0, 180.0)),
            "more across than down"
        );
        assert!(!pulled_back((100.0, 100.0), (100.0, 20.0)), "up");
    }

    /// Past the last card the pile is the client's ghost card, which says the pile is done, and
    /// no chip beside it.
    #[test]
    fn the_end_of_the_pile_is_the_client_s_ghost() {
        fn app() -> Element {
            rsx! {
                SwipePile {
                    pile: Pile::End,
                    message: set_cards::EMPTY,
                    failed: set_cards::MORE_FAILED,
                    stack: rsx! {},
                    loading: rsx! {},
                    end: rsx! { div { class: "ghost", {set_cards::END} } },
                    on_back_one: move |()| {},
                    on_retry: move |()| {},
                }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains("pile-end") && html.contains(set_cards::END),
            "{html}"
        );
        assert!(!html.contains(set_cards::BACK_ONE), "{html}");
    }
}
