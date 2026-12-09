//! The Decks list's controls, which the app and the web draw: Group by, Sort (its key chips,
//! then the chip that turns the order around), and the color row with All, the five colors and,
//! when any deck has a tag, the Tags fold with the picked tags kept in view while it is shut;
//! the full tag row folds open under it. Every tap goes out as the model's [`Action`].

use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_ui::deck::list::{GroupBy, Show, Sort, SortBy};
use zwipe_ui::screens::deck_list::{self, Action};

use crate::{Chip, FoldCaret};

/// The controls for `group_by`, `sort` (offering `sort_keys`), `show` and the decks' `tags`, the
/// tag row open while `tags_open`. `settle` marks each row for the page's settle; `tags_fold`
/// wraps the Tags chip and its kept picks in a span of that class.
#[component]
pub fn DeckListControls(
    group_by: GroupBy,
    sort: Sort,
    sort_keys: Vec<SortBy>,
    show: Show,
    tags: Vec<(String, String)>,
    tags_open: bool,
    on_action: EventHandler<Action>,
    #[props(default)] settle: bool,
    #[props(default)] tags_fold: Option<&'static str>,
) -> Element {
    let settle = settle.then_some("");
    let kept: Vec<(String, String)> = if tags_open {
        Vec::new()
    } else {
        tags.iter()
            .filter(|(key, _)| show.tags.contains(key))
            .cloned()
            .collect()
    };
    let fold = rsx! {
        Chip {
            selected: tags_open,
            onclick: move |_| on_action.call(Action::ToggleTagFold),
            // The rows' disclosure arrow at the left, as on every fold: sideways shut, down open.
            FoldCaret { class: if tags_open { "chip-fold-arrow expanded" } else { "chip-fold-arrow" } }
            {deck_list::TAGS}
        }
        for (key, label) in kept {
            Chip {
                key: "{key}",
                selected: true,
                onclick: move |_| on_action.call(Action::ToggleTag(key.clone())),
                "{label}"
            }
        }
    };
    rsx! {
        div { class: "chip-row", "data-settle": settle,
            span { class: "chip-row-label", {deck_list::GROUP_BY} }
            for option in GroupBy::ALL {
                Chip {
                    key: "{option.label()}",
                    selected: group_by == option,
                    onclick: move |_| on_action.call(Action::PickGroupBy(option)),
                    "{option.label()}"
                }
            }
        }
        // The key chips pick, the last chip turns the order around.
        div { class: "chip-row", "data-settle": settle,
            span { class: "chip-row-label", {deck_list::SORT} }
            for by in sort_keys {
                Chip {
                    key: "{by.label()}",
                    selected: sort.by == by,
                    onclick: move |_| on_action.call(Action::PickSort(by)),
                    "{by.label()}"
                }
            }
            Chip {
                selected: false,
                onclick: move |_| on_action.call(Action::FlipSortDirection),
                "{sort.direction}"
            }
        }
        // The colors carry their own meaning, so the row needs no label.
        div { class: "chip-row", "data-settle": settle,
            Chip {
                selected: show.is_all(),
                onclick: move |_| on_action.call(Action::ShowAll),
                {deck_list::SHOW_ALL}
            }
            for color in Color::all() {
                Chip {
                    key: "{color.to_short_name()}",
                    selected: show.colors.contains(&color),
                    onclick: move |_| on_action.call(Action::ToggleColor(color)),
                    i {
                        class: "ms ms-{color.to_short_name().to_lowercase()} ms-cost",
                        "aria-hidden": "true",
                    }
                    span { class: "sr-only", "{color.to_long_name()}" }
                }
            }
            if !tags.is_empty() {
                if let Some(class) = tags_fold {
                    span { class, {fold} }
                } else {
                    {fold}
                }
            }
        }
        if !tags.is_empty() {
            div { class: if tags_open { "collapsible open" } else { "collapsible" },
                div { class: "collapsible-inner",
                    div { class: "chip-row", "data-settle": settle,
                        for (key, label) in tags {
                            Chip {
                                key: "{key}",
                                selected: show.tags.contains(&key),
                                onclick: move |_| on_action.call(Action::ToggleTag(key.clone())),
                                "{label}"
                            }
                        }
                    }
                }
            }
        }
    }
}
