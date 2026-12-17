//! The Decks list's controls, which the app and the web draw: Group by, Sort (its key chips,
//! then the chip that turns the order around), and the color row with All, the five colors and,
//! when any deck has a tag, the Tags fold with the picked tags kept in view while it is shut;
//! the full tag row folds open under it. Every tap goes out as the model's [`Action`].

use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_ui::deck::list::{GroupBy, Show, Sort, SortBy};
use zwipe_ui::screens::deck_list::{self, Action};

use crate::{Chip, FoldCaret, SortDirectionChips};

/// The controls for `group_by`, `sort` (offering `sort_keys`), `show` and the decks' `tags`, the
/// tag row open while `tags_open`. `settle` marks each row for the page's settle; `tags_fold_class`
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
    #[props(default)] tags_fold_class: Option<&'static str>,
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
        // A fold, not a filter: open turns the caret and keeps the chip's neutral fill, since
        // accent means something picked.
        Chip {
            selected: false,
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
        // The key chips pick, the two after the rule pick the order.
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
            SortDirectionChips { direction: sort.direction, on_pick: move |_| on_action.call(Action::FlipSortDirection) }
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
                if let Some(class) = tags_fold_class {
                    span { class, {fold} }
                } else {
                    {fold}
                }
            }
        }
        if !tags.is_empty() {
            div { class: if tags_open { "collapsible open" } else { "collapsible" },
                // Shut, its chips leave the Tab order.
                inert: (!tags_open).then_some(true),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Props, Clone, PartialEq)]
    #[expect(
        clippy::struct_excessive_bools,
        reason = "one flag per prop the tests turn"
    )]
    struct Case {
        tags: bool,
        picked: bool,
        tags_open: bool,
        settle: bool,
        tags_fold_class: Option<&'static str>,
    }

    #[expect(non_snake_case, reason = "a component")]
    #[expect(
        clippy::needless_pass_by_value,
        reason = "a component takes its props by value"
    )]
    fn Controls(case: Case) -> Element {
        let tags = if case.tags {
            vec![
                ("ramp".to_owned(), "Ramp".to_owned()),
                ("tokens".to_owned(), "Tokens".to_owned()),
            ]
        } else {
            Vec::new()
        };
        let mut show = Show::default();
        if case.picked {
            show.tags.insert("ramp".to_owned());
        }
        rsx! {
            DeckListControls {
                group_by: GroupBy::None,
                sort: Sort::default(),
                sort_keys: SortBy::ALL.to_vec(),
                show,
                tags,
                tags_open: case.tags_open,
                on_action: |_| {},
                settle: case.settle,
                tags_fold_class: case.tags_fold_class,
            }
        }
    }

    fn render(case: Case) -> String {
        let mut dom = VirtualDom::new_with_props(Controls, case);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn case() -> Case {
        Case {
            tags: true,
            picked: true,
            tags_open: false,
            settle: false,
            tags_fold_class: None,
        }
    }

    #[test]
    fn no_tags_draws_no_tags_chip_and_no_fold() {
        let html = render(Case {
            tags: false,
            ..case()
        });
        assert!(!html.contains(deck_list::TAGS), "{html}");
        assert!(!html.contains("collapsible"), "{html}");
    }

    #[test]
    fn shut_tags_keep_the_picked_tag_in_the_show_row() {
        let html = render(case());
        let fold = html.find("collapsible").expect("the tag fold");
        let kept = html.find(">Ramp<").expect("the kept pick");
        assert!(kept < fold, "{html}");
        assert_eq!(html.matches(">Tokens<").count(), 1, "{html}");
    }

    #[test]
    fn the_kept_pick_sits_in_the_fold_class_span() {
        let html = render(Case {
            tags_fold_class: Some("deck-tags-fold"),
            ..case()
        });
        let span = html
            .find(r#"<span class="deck-tags-fold">"#)
            .expect("the span");
        let fold = html.find("collapsible").expect("the tag fold");
        let kept = html.find(">Ramp<").expect("the kept pick");
        assert!(span < kept && kept < fold, "{html}");
    }

    #[test]
    fn open_tags_keep_no_pick_in_the_show_row() {
        let html = render(Case {
            tags_open: true,
            ..case()
        });
        assert_eq!(html.matches(">Ramp<").count(), 1, "{html}");
    }

    #[test]
    fn no_settle_writes_no_data_settle() {
        assert!(!render(case()).contains("data-settle"));
        assert!(
            render(Case {
                settle: true,
                ..case()
            })
            .contains("data-settle")
        );
    }
}
