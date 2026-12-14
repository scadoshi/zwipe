//! A sort row's order: Ascending and Descending as two chips, set apart from the sort keys.

use dioxus::prelude::*;
use zwipe_core::domain::card::search_card::card_filter::sort_direction::SortDirection;

use crate::{Chip, ChipGhostItem};

/// Both directions, in the order the chips show them.
const DIRECTIONS: [SortDirection; 2] = [SortDirection::Ascending, SortDirection::Descending];

/// A thin rule, then a chip for each direction, kept on one line together, with `direction` lit. A tap on the other one calls
/// `on_pick` with it; a tap on the lit one does nothing.
#[component]
pub fn SortDirectionChips(
    direction: SortDirection,
    on_pick: EventHandler<SortDirection>,
) -> Element {
    rsx! {
        // One unit, so a row that wraps takes the pair to the next line together.
        span { class: "sort-direction",
            span { class: "chip-row-rule", "aria-hidden": "true" }
            for option in DIRECTIONS {
                Chip {
                    key: "{option}",
                    selected: direction == option,
                    onclick: move |_| {
                        if direction != option {
                            on_pick.call(option);
                        }
                    },
                    "{option}"
                }
            }
        }
    }
}

/// The ghosts of [`SortDirectionChips`], `direction` lit, to chain after a sort row's key ghosts.
#[must_use]
pub fn sort_direction_ghosts(direction: SortDirection) -> impl Iterator<Item = ChipGhostItem> {
    DIRECTIONS
        .into_iter()
        .map(move |option| ChipGhostItem::words(option.to_string(), direction == option))
}
