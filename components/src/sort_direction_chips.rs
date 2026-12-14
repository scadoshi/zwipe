//! A sort row's order: Ascending and Descending as two chips, set apart from the sort keys.

use dioxus::prelude::*;
use zwipe_core::domain::card::search_card::card_filter::sort_direction::SortDirection;

use crate::{Chip, ChipGhost};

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

/// [`SortDirectionChips`] while its screen loads, `direction` lit: the same rule and the two chips'
/// ghosts in one unit, for a sort row ghost's `trailing`, so they sit where the loaded ones do.
#[component]
pub fn SortDirectionGhost(direction: SortDirection) -> Element {
    rsx! {
        span { class: "sort-direction",
            span { class: "chip-row-rule", "aria-hidden": "true" }
            for option in DIRECTIONS {
                ChipGhost { key: "{option}", label: option.to_string(), selected: direction == option }
            }
        }
    }
}
