//! The Commanders lists' Show and Sort rows, drawn under each list's heading.

use dioxus::prelude::*;
use zwipe_ui::commander::maybeboard::{Sort, SortBy};
use zwipe_ui::screens::commander_maybeboard::{ART, SHOW};
use zwipe_ui::screens::deck_list::SORT;

use crate::Chip;

/// The Show row: Art alone, lit while `art`; colors come from the screen's filter.
#[component]
pub fn ShowArtRow(art: bool, on_toggle: EventHandler<()>) -> Element {
    rsx! {
        div { class: "chip-row", "data-settle": "",
            span { class: "stat-chip stat-chip-p1 chip-row-label", {SHOW} }
            Chip { selected: art, onclick: move |_| on_toggle.call(()), {ART} }
        }
    }
}

/// The Sort row, as on Decks: a chip per key, then one that turns the order around. Each press
/// hands the new order to `on_sort`.
#[component]
pub fn SortRow(sort: Sort, on_sort: EventHandler<Sort>) -> Element {
    rsx! {
        div { class: "chip-row",
            span { class: "stat-chip stat-chip-p1 chip-row-label", {SORT} }
            for by in SortBy::ALL {
                Chip {
                    key: "{by.label()}",
                    selected: sort.by == by,
                    onclick: move |_| on_sort.call(Sort { by, ..sort }),
                    "{by.label()}"
                }
            }
            Chip {
                selected: false,
                onclick: move |_| on_sort.call(Sort { direction: sort.direction.flipped(), ..sort }),
                "{sort.direction}"
            }
        }
    }
}
