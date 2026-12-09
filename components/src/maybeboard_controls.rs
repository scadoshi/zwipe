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
        order.push(at(&SortDirection::Descending.to_string()));
        assert!(
            order.is_sorted() && order[4] < usize::MAX,
            "keys, then the direction: {html}"
        );
        assert_eq!(html.matches("chip selected").count(), 1, "{html}");
        assert!(
            html.contains(&format!("chip selected\">{}<", SortBy::Name.label())),
            "{html}"
        );
    }
}
