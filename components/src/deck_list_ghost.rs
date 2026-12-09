//! The Decks list while it loads, which the app and the web draw. The controls: each plain label
//! as a line of ghost text, then its chips as the live chips' own boxes, the color row's chips
//! outlined in their colors with no symbol. The list: five rows with no group head, as Group by
//! None draws them, each the live entry with the art as a ghost box, the name as ghost bars and
//! the pips and chips in their own boxes, drawn invisible.

use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_ui::deck::list::{GroupBy, Sort, SortBy};
use zwipe_ui::screens::deck_list;

use crate::{ChipGhost, GhostText};

/// A row's chips after its name line: the format, the commander's name, the count toward the
/// target in the bare chip's tone, then the price, each as `(tone class, words as wide as a
/// loaded chip's)`, so they wrap where a loaded row's do.
const ROW_CHIPS: [(&str, &str); 4] = [
    ("stat-chip-p3", "Commander"),
    ("stat-chip-p3", "Atraxa, Praetors' Voice"),
    ("", "100/100 cards"),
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

/// A plain row label's ghost: the label's own element holding a line of ghost text.
#[component]
fn LabelGhost(label: &'static str) -> Element {
    let chars = u16::try_from(label.chars().count()).unwrap_or(u16::MAX);
    rsx! {
        span { class: "chip-row-label", GhostText { chars } }
    }
}

/// Group by, Sort and the color row while the decks load, `group_by` and `sort` picked as the
/// loaded rows will have them.
#[component]
pub fn DeckListControlsGhost(group_by: GroupBy, sort: Sort) -> Element {
    rsx! {
        div { class: "chip-row", "aria-hidden": "true",
            LabelGhost { label: deck_list::GROUP_BY }
            for option in GroupBy::ALL {
                ChipGhost { key: "{option.label()}", label: option.label().to_owned(), selected: option == group_by }
            }
        }
        div { class: "chip-row", "aria-hidden": "true",
            LabelGhost { label: deck_list::SORT }
            for by in SortBy::ALL {
                ChipGhost { key: "{by.label()}", label: by.label().to_owned(), selected: by == sort.by }
            }
            ChipGhost { label: sort.direction.to_string() }
        }
        div { class: "chip-row deck-color-row", "aria-hidden": "true",
            ChipGhost { label: deck_list::SHOW_ALL.to_owned(), selected: true }
            for color in Color::all() {
                button {
                    key: "{color.to_short_name()}",
                    r#type: "button",
                    class: "chip ghost-box",
                    tabindex: "-1",
                    i { class: "ms ms-{color.to_short_name().to_lowercase()} ms-cost" }
                }
            }
        }
    }
}

/// The decks while they load.
#[component]
pub fn DeckListGhost() -> Element {
    rsx! {
        div { class: "deck-group deck-ungrouped", "aria-hidden": "true",
            div { class: "deck-fold-body",
                div { class: "deck-fold-inner",
                    for (i, words) in NAMES.into_iter().enumerate() {
                        div { key: "{i}", class: "card-row deck-row",
                            div { class: "deck-list-row",
                                div { class: "skeleton-bar skeleton-deck-list-art" }
                                div { class: "deck-row-text",
                                    div { class: "deck-row-title",
                                        div { class: "deck-list-name",
                                            for (j, chars) in words.iter().enumerate() {
                                                span { key: "{j}", class: "skeleton-bar ghost-text", style: "width: {chars}ch;" }
                                                " "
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
            html.matches("class=\"card-row deck-row\"").count(),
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
