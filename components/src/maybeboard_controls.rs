//! The Commanders lists' Show and Sort rows, drawn under each list's heading, and the two lists
//! while they load.

use dioxus::prelude::*;
use zwipe_ui::commander::deal::LIST_PAGE_ROWS;
use zwipe_ui::commander::maybeboard::{Sort, SortBy};
use zwipe_ui::commander::more_page::{MORE_PAGE, SHOW_MORE};
use zwipe_ui::screens::commander_maybeboard::{ART, BOARD_TITLE, SHOW, SWIPE};
use zwipe_ui::screens::deck_list::SORT;
use zwipe_ui::screens::suggested_commanders::LIST_TITLE;

use crate::{
    CardRowGhost, Chip, ChipGhost, ChipGhostItem, ChipRowGhost, PlainSectionGhost, QuickAddGhost,
    SortDirectionChips, SortDirectionGhost,
};

/// The Commanders lists' section classes: card rows that enter as a list's do, laid out as a card
/// list, with Show more under it.
pub const COMMANDER_LIST_CLASS: &str = "row-enter maybeboard-list card-list-fold";

/// How many rows the Maybeboard's list ghosts while it loads: a full page, as many as the loaded
/// list shows before Show more, so Suggested's ghost sits where Suggested lands under a long list.
const MAYBEBOARD_GHOST_ROWS: usize = MORE_PAGE;

/// The Maybeboard while it loads: the list's head, Swipe and the more options button in it, over its
/// Quick add, Show with Art lit while `art`, Sort with `sort` picked, and its ghost rows.
#[component]
pub fn MaybeboardGhost(art: bool, sort: Sort) -> Element {
    rsx! {
        PlainSectionGhost {
            chars: BOARD_TITLE.len(),
            action: SWIPE,
            menu: true,
            class: COMMANDER_LIST_CLASS,
            QuickAddGhost {}
            ChipRowGhost {
                label: SHOW,
                class: "chip-row-inline",
                chips: vec![ChipGhostItem::words(ART, art)],
            }
            ChipRowGhost {
                label: SORT,
                class: "chip-row-inline",
                chips: SortBy::ALL
                    .into_iter()
                    .map(|by| ChipGhostItem::words(by.label(), sort.by == by))
                    .collect::<Vec<_>>(),
                trailing: rsx! { SortDirectionGhost { direction: sort.direction } },
            }
            for i in 0..MAYBEBOARD_GHOST_ROWS {
                CardRowGhost { key: "{i}" }
            }
        }
    }
}

/// Suggested while it loads: the list's head with its `?`, Swipe and the more options button over
/// Show with Art lit while `art` and a page of ghost rows, then Show more.
#[component]
pub fn SuggestedGhost(art: bool) -> Element {
    rsx! {
        PlainSectionGhost {
            chars: LIST_TITLE.len(),
            action: SWIPE,
            menu: true,
            hint: true,
            class: COMMANDER_LIST_CLASS,
            ChipRowGhost {
                label: SHOW,
                class: "chip-row-inline",
                chips: vec![ChipGhostItem::words(ART, art)],
            }
            for i in 0..LIST_PAGE_ROWS {
                CardRowGhost { key: "{i}" }
            }
        }
        div { class: "card-list-more", ChipGhost { label: SHOW_MORE } }
    }
}

/// The Show row: Art alone, lit while `art`; colors come from the screen's filter.
#[component]
pub fn ShowArtRow(art: bool, on_toggle: EventHandler<()>) -> Element {
    rsx! {
        div { class: "chip-row chip-row-inline", "data-settle": "",
            span { class: "chip-row-label", {SHOW} }
            Chip { selected: art, onclick: move |_| on_toggle.call(()), {ART} }
        }
    }
}

/// The Sort row, as on Decks: a chip per key, then one that turns the order around. Each press
/// hands the new order to `on_sort`.
#[component]
pub fn SortRow(sort: Sort, on_sort: EventHandler<Sort>) -> Element {
    rsx! {
        div { class: "chip-row chip-row-inline",
            span { class: "chip-row-label", {SORT} }
            for by in SortBy::ALL {
                Chip {
                    key: "{by.label()}",
                    selected: sort.by == by,
                    onclick: move |_| on_sort.call(Sort { by, ..sort }),
                    "{by.label()}"
                }
            }
            SortDirectionChips { direction: sort.direction, on_pick: move |direction| on_sort.call(Sort { direction, ..sort }) }
        }
    }
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::card::search_card::card_filter::sort_direction::SortDirection;

    use super::*;

    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn show_lights_art_only_while_art_is_on() {
        let on = render(|| rsx! { ShowArtRow { art: true, on_toggle: |()| {} } });
        let off = render(|| rsx! { ShowArtRow { art: false, on_toggle: |()| {} } });
        assert!(
            on.find(SHOW) < on.find(ART) && on.contains("chip selected"),
            "{on}"
        );
        assert!(!off.contains("chip selected"), "{off}");
    }

    #[test]
    fn sort_lights_its_key_alone_and_ends_on_the_direction() {
        let html = render(|| {
            let sort = Sort {
                by: SortBy::Name,
                direction: SortDirection::Descending,
            };
            rsx! { SortRow { sort, on_sort: |_| {} } }
        });
        let at = |label: &str| html.find(&format!(">{label}<")).unwrap_or(usize::MAX);
        let mut order: Vec<usize> = SortBy::ALL.iter().map(|by| at(by.label())).collect();
        order.push(at(&SortDirection::Ascending.to_string()));
        order.push(at(&SortDirection::Descending.to_string()));
        assert!(
            order.is_sorted() && order[5] < usize::MAX,
            "keys, then both directions: {html}"
        );
        assert_eq!(html.matches("chip selected").count(), 2, "{html}");
        assert!(
            html.contains(&format!("chip selected\">{}<", SortDirection::Descending)),
            "{html}"
        );
        assert!(
            html.contains(&format!("chip selected\">{}<", SortBy::Name.label())),
            "{html}"
        );
    }
}
