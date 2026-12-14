//! Ascending and Descending chips that wrap together in a sort row.

use dioxus::prelude::*;
use zwipe_core::domain::card::search_card::card_filter::sort_direction::SortDirection;

use crate::{Chip, ChipGhost};

/// Both directions, in the order the chips show them.
const DIRECTIONS: [SortDirection; 2] = [SortDirection::Ascending, SortDirection::Descending];

/// Keeps both direction chips on one line with `direction` selected.
/// Tapping the other chip calls `on_pick` with its direction. Tapping the selected chip does nothing.
#[component]
pub fn SortDirectionChips(
    direction: SortDirection,
    on_pick: EventHandler<SortDirection>,
) -> Element {
    rsx! {
        // One unit, so a row that wraps takes the pair to the next line together.
        span { class: "sort-direction",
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

/// Shows two placeholders for [`SortDirectionChips`] while the sort row loads.
/// The pair wraps together with `direction` selected, matching the loaded row.
#[component]
pub fn SortDirectionGhost(direction: SortDirection) -> Element {
    rsx! {
        span { class: "sort-direction",
            for option in DIRECTIONS {
                ChipGhost { key: "{option}", label: option.to_string(), selected: direction == option }
            }
        }
    }
}
