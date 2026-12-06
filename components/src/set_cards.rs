//! A set's page bodies, shared by both clients over the `set_cards` model: the grid with its paging, ghost, failure and empty lines, and the swipe pile's states around the client's own stack.

use std::collections::HashMap;

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_ui::screens::set_cards::{self, Action, Pile, Status};

use crate::list_end::{ListEnd, NextPageOnEnd};
use crate::{CardResultsGrid, CardResultsGridGhost, LoadFailed};

/// The set page's grid for `status`: the cards in the results grid, paging at its end while `has_more`, or ending on the failed page's line with Retry when `page_failed`; the ghost; the failure with Retry; or `message` in `message_class`, the client's line class. Each card shows the face `faces` holds for it, else its front. Every tap goes to `on_action`.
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
    #[props(default)] faces: HashMap<Uuid, usize>,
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
        Status::Loading => rsx! { CardResultsGridGhost { titled: false } },
        Status::Failed => rsx! {
            LoadFailed {
                message: set_cards::LOAD_FAILED,
                on_retry: move |()| on_action.call(Action::Retry),
            }
        },
        Status::Unknown | Status::Empty => rsx! {
            p { class: message_class,
                span { class: "chip-note", {message.unwrap_or(set_cards::EMPTY)} }
            }
        },
    }
}

/// The swipe pile for `pile`: `stack` (the client's swipe stack) while cards show, `loading` while they load, the end line with Back one past the last card, the failed page's line with Retry, or `message` when there is none.
#[component]
pub fn SetPile(
    pile: Pile,
    message: Option<&'static str>,
    stack: Element,
    loading: Element,
    on_action: EventHandler<Action>,
) -> Element {
    match pile {
        Pile::Showing => stack,
        Pile::Loading => loading,
        Pile::End => rsx! {
            div { class: "dict-empty",
                span { class: "chip-note", {set_cards::END} }
                button { class: "chip", onclick: move |_| on_action.call(Action::BackOne), {set_cards::BACK_ONE} }
            }
        },
        Pile::Failed => rsx! {
            LoadFailed {
                message: set_cards::MORE_FAILED,
                on_retry: move |()| on_action.call(Action::Retry),
            }
        },
        Pile::Empty => rsx! {
            div { class: "dict-empty",
                span { class: "chip-note", {message.unwrap_or(set_cards::EMPTY)} }
            }
        },
    }
}
