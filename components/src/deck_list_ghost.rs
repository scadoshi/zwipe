//! The Decks list while it loads, which the app and the web draw. The controls: each plain label
//! as a line of ghost text, then its chips as the live chips' own boxes; the color row has no
//! label. The list: five rows with no group head, as Group by
//! None draws them, each the live entry with the art as a ghost box, the name as ghost bars and
//! the pips and chips in their own boxes, drawn invisible.

use std::iter;

use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_ui::deck::list::{GroupBy, Sort, SortBy};
use zwipe_ui::screens::deck_list;
use zwipe_ui::screens::home::{DeckChip, DeckShape};

use crate::{ChipGhostItem, ChipRowGhost, SortDirectionGhost, deck_entry};

/// A row's chips after its name line: the format, the commander's name, the count toward the
/// target in the warning tone a deck still short of its size wears, then the price, each as `(tone class, words as wide as a
/// loaded chip's)`, so they wrap where a loaded row's do.
const ROW_CHIPS: [(&str, &str); 4] = [
    ("", "Commander"),
    ("stat-chip-zone", "Atraxa, Praetors' Voice"),
    ("stat-chip-warning", "100/100 cards"),
    ("stat-chip-money", "$000.00"),
];

/// The rows' names, each its words' widths in characters, varied so the list reads like mixed
/// decks.
const NAMES: [&[u8]; 5] = [
    &[11, 10, 6, 2],
    &[7, 3, 9, 8],
    &[8, 2, 3, 8, 2],
    &[9, 6, 10],
    &[5, 7, 4, 9],
];

/// Group by, Sort and the color row while the decks load, `group_by` and `sort` picked as the
/// loaded rows will have them.
#[component]
pub fn DeckListControlsGhost(group_by: GroupBy, sort: Sort) -> Element {
    rsx! {
        ChipRowGhost {
            label: deck_list::GROUP_BY,
            chips: GroupBy::ALL.map(|option| ChipGhostItem::words(option.label(), option == group_by)).to_vec(),
        }
        ChipRowGhost {
            label: deck_list::SORT,
            chips: SortBy::ALL
                .into_iter()
                .map(|by| ChipGhostItem::words(by.label(), by == sort.by))
                .collect::<Vec<_>>(),
            trailing: rsx! { SortDirectionGhost { direction: sort.direction } },
        }
        // The Tags fold ends the color row, its arrow's room held by a wide space.
        ChipRowGhost {
            chips: iter::once(ChipGhostItem::words(deck_list::SHOW_ALL, true))
                .chain(Color::all().into_iter().map(ChipGhostItem::Pip))
                .chain(iter::once(ChipGhostItem::words(format!("\u{2003}{}", deck_list::TAGS), false)))
                .collect::<Vec<_>>(),
        }
    }
}

/// The decks while they load.
#[component]
pub fn DeckListGhost() -> Element {
    rsx! {
        DeckRowsGhost { names: &NAMES }
    }
}

/// The Decks list's rows while they load, as [`DeckListGhost`] draws them, one per entry of
/// `names`, each its name's words' widths in characters.
#[component]
pub fn DeckRowsGhost(names: &'static [&'static [u8]]) -> Element {
    rsx! {
        crate::DeckUngrouped { ghost: true,
            for (i, words) in names.iter().enumerate() {
                div { key: "{i}", class: "card-row deck-row card-row-ghost",
                    div { class: "deck-list-row",
                        div { class: "skeleton-bar skeleton-deck-list-art" }
                        div { class: "deck-row-text",
                            div { class: "deck-row-title",
                                div { class: "deck-list-name",
                                    for (j, chars) in words.iter().enumerate() {
                                        span { key: "{j}", class: "skeleton-bar ghost-text", style: "width: {chars}ch;" }
                                        if j + 1 < words.len() {
                                            " "
                                        }
                                    }
                                }
                                span { class: "identity-pips ghost-box",
                                    i { class: "ms ms-w ms-cost" }
                                    i { class: "ms ms-u ms-cost" }
                                }
                            }
                            div { class: "deck-row-chips",
                                for (tone, words) in ROW_CHIPS {
                                    span { key: "{words}", class: "stat-chip ghost-box {tone}", span { {words} } }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Decks' rows while they load, each in the shape of `shapes` it stood in before: as many art
/// crops and pips, a name of words as long, and chips as long in their colors, so it wraps where
/// the row will.
#[component]
pub fn DeckShapesGhost(shapes: Vec<DeckShape>) -> Element {
    rsx! {
        crate::DeckUngrouped { ghost: true,
            for (i, shape) in shapes.into_iter().enumerate() {
                div { key: "{i}", class: "card-row deck-row card-row-ghost",
                    div { class: "deck-list-row",
                        for crop in 0..shape.art {
                            div { key: "{crop}", class: "skeleton-bar skeleton-deck-list-art" }
                        }
                        div { class: "deck-row-text",
                            div { class: "deck-row-title",
                                div { class: "deck-list-name",
                                    for (j, chars) in shape.name.iter().enumerate() {
                                        span { key: "{j}", class: "skeleton-bar ghost-text", style: "width: {chars}ch;" }
                                        if j + 1 < shape.name.len() {
                                            " "
                                        }
                                    }
                                }
                                if shape.pips > 0 {
                                    span { class: "identity-pips ghost-box",
                                        for pip in 0..shape.pips {
                                            i { key: "{pip}", class: "ms ms-w ms-cost" }
                                        }
                                    }
                                }
                            }
                            div { class: "deck-row-chips",
                                for (j, (chip, chars)) in shape.chips.iter().enumerate() {
                                    span { key: "{j}", class: "{chip_class(*chip)} ghost-box",
                                        {"0".repeat(usize::from(*chars))}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The classes a loaded row gives `chip`.
const fn chip_class(chip: DeckChip) -> &'static str {
    match chip {
        DeckChip::Format => "stat-chip stat-chip-muted",
        DeckChip::Zone => "stat-chip stat-chip-zone",
        DeckChip::Count => deck_entry::count_class(/* off_size */ false),
        DeckChip::OffCount => deck_entry::count_class(/* off_size */ true),
        DeckChip::Price => "stat-chip stat-chip-money",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(component: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(component);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_list_ghost_is_five_live_rows_with_every_chip_a_ghost_box_and_no_head() {
        let html = render(DeckListGhost);
        assert_eq!(
            html.matches("class=\"card-row deck-row card-row-ghost\"")
                .count(),
            NAMES.len(),
            "{html}"
        );
        assert_eq!(
            html.matches("class=\"stat-chip ghost-box").count(),
            NAMES.len() * ROW_CHIPS.len(),
            "{html}"
        );
        assert!(!html.contains("deck-fold-head"), "{html}");
    }

    #[test]
    fn a_name_s_words_are_spaced_apart_and_nothing_follows_the_last() {
        fn shaped() -> Element {
            let row = DeckShape {
                art: 0,
                pips: 1,
                name: vec![5, 4],
                chips: Vec::new(),
            };
            rsx! { DeckShapesGhost { shapes: vec![row] } }
        }
        for html in [render(shaped), render(DeckListGhost)] {
            assert!(
                html.contains("</span> <span class=\"skeleton-bar ghost-text\""),
                "{html}"
            );
            assert!(!html.contains("</span> </div>"), "{html}");
        }
    }

    #[test]
    fn a_shaped_row_has_as_many_crops_pips_words_and_chips_as_the_row_it_stands_for() {
        fn shaped() -> Element {
            let bare = DeckShape {
                art: 0,
                pips: 0,
                name: vec![5, 4],
                chips: vec![(DeckChip::Count, 7)],
            };
            let paired = DeckShape {
                art: 2,
                pips: 3,
                name: vec![8],
                chips: vec![(DeckChip::Zone, 22), (DeckChip::OffCount, 12)],
            };
            rsx! { DeckShapesGhost { shapes: vec![bare, paired] } }
        }
        let html = render(shaped);
        for (part, count) in [
            ("card-row-ghost", 2),
            ("skeleton-deck-list-art", 2),
            ("identity-pips", 1),
            ("ms-cost", 3),
            ("ghost-text", 3),
            (r#"class="stat-chip ghost-box""#, 1),
            ("stat-chip-warning ghost-box", 1),
        ] {
            assert_eq!(html.matches(part).count(), count, "{part}: {html}");
        }
    }

    /// The labels are plain text, so their ghosts are text lines, never boxes, and the color
    /// row has no label.
    #[test]
    fn the_controls_ghost_labels_are_text_lines() {
        fn controls() -> Element {
            rsx! { DeckListControlsGhost { group_by: GroupBy::None, sort: Sort::default() } }
        }
        let html = render(controls);
        assert_eq!(
            html.matches("class=\"chip-row-label\"").count(),
            2,
            "{html}"
        );
        assert!(!html.contains("chip-row-label ghost-box"), "{html}");
        assert!(
            html.matches("class=\"chip ghost-box\"").count() >= 5,
            "{html}"
        );
    }
}
