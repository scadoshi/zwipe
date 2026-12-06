//! The Sets page's list, drawn the way the deck list draws decks: a collapsible group per release year, each set a row with its symbol where a deck's art leads, its name, then its chips (the Previews badge, the code, the release date and the card count). Over the years sits the Year control, which opens the year picker. The ghost is the same boxes with nothing in them.

use dioxus::prelude::*;
use zwipe_ui::screens::set_list::{self, Action, Body, Listing, Row, Year};

use crate::{Chip, LoadFailed, PickerSearch, PickerSheet, Pressable, SetSymbol, use_overlay_back_action};

/// The year picker's search field.
const SEARCH_ID: &str = "set-year-search";

/// The Sets page below its header, for `body`: the ghost, the failure with Retry, the empty line, or the Year control over the picked years, the picker up while `years_open` with its field's text in `search`. Every tap goes to `on_action`. `class` is the client's column class.
#[component]
pub fn SetList(
    body: Body,
    class: String,
    years_open: Signal<bool>,
    search: Signal<String>,
    on_action: EventHandler<Action>,
) -> Element {
    rsx! {
        div { class: "flex-col deck-list-stack set-list {class}",
            match body {
                Body::Loading => rsx! { SetListGhost {} },
                Body::Failed(line) => rsx! {
                    LoadFailed { message: line, on_retry: move |()| on_action.call(Action::Retry) }
                },
                Body::Empty(line) => rsx! {
                    div { class: "message-empty", span { class: "chip-note", {line} } }
                },
                Body::Years(Listing { years, label, all, choices, matches }) => rsx! {
                    div { class: "chip-row set-year-filter",
                        span { class: "stat-chip stat-chip-p1 chip-row-label", {set_list::YEARS_TITLE} }
                        Chip { selected: true, onclick: move |_| years_open.set(true), "{label}" }
                    }
                    YearPicker { open: years_open, search, all, choices, matches, on_action }
                    for year in years {
                        SetYear {
                            key: "{year.heading}",
                            year,
                            ontoggle: move |heading| on_action.call(Action::Toggle(heading)),
                            onopen: move |code| on_action.call(Action::Open(code)),
                        }
                    }
                },
            }
        }
    }
}

/// The year picker: the search, then [`set_list::ALL_YEARS`] and a chip per year the search keeps, toggling it on the page, then the sets whose name or code holds the search, each opening its set.
#[component]
fn YearPicker(
    open: Signal<bool>,
    search: Signal<String>,
    all: bool,
    choices: Vec<set_list::YearChoice>,
    matches: Vec<Row>,
    on_action: EventHandler<Action>,
) -> Element {
    let back = use_callback(move |()| open.set(false));
    let layer = use_overlay_back_action(open.into(), back);
    rsx! {
        PickerSheet {
            open,
            layer: layer(),
            title: set_list::YEARS_TITLE,
            search_id: SEARCH_ID,
            on_back: move |()| back.call(()),
            div { class: "tag-controls",
                PickerSearch { id: SEARCH_ID, placeholder: set_list::SEARCH_PLACEHOLDER, query: search }
            }
            div { class: "tag-grid set-year-grid",
                if search.read().trim().is_empty() {
                    Chip { selected: all, onclick: move |_| on_action.call(Action::AllYears), {set_list::ALL_YEARS} }
                }
                for choice in choices {
                    YearChip { key: "{choice.heading}", choice, on_action }
                }
                if !matches.is_empty() {
                    div { class: "flex-col deck-list-stack set-year-matches",
                        for row in matches {
                            SetRow { key: "{row.code}", row, onopen: move |code| on_action.call(Action::Open(code)) }
                        }
                    }
                }
            }
        }
    }
}

/// One year's chip in the picker, toggling the year on the page.
#[component]
fn YearChip(choice: set_list::YearChoice, on_action: EventHandler<Action>) -> Element {
    let heading = choice.heading.clone();
    rsx! {
        Chip {
            selected: choice.picked,
            onclick: move |_| on_action.call(Action::PickYear(heading.clone())),
            "{choice.heading}"
        }
    }
}

/// One release year's group: the header with the year and how many sets it holds, folding the rows under it.
#[component]
fn SetYear(year: Year, ontoggle: EventHandler<String>, onopen: EventHandler<String>) -> Element {
    let expanded = year.expanded;
    let count = year.rows.len();
    let heading = year.heading.clone();
    rsx! {
        div {
            class: if expanded { "card-group deck-group set-year row-enter" } else { "card-group deck-group set-year row-enter collapsed" },
            Pressable {
                class: if expanded { "card-group-header group-collapsible expanded" } else { "card-group-header group-collapsible" },
                expanded,
                onpress: move |()| ontoggle.call(heading.clone()),
                span { class: "card-row-arrow", "▸" }
                "{year.heading} ({count})"
            }
            div {
                class: if expanded { "collapsible open" } else { "collapsible" },
                inert: (!expanded).then_some(true),
                div { class: "collapsible-inner",
                    for row in year.rows {
                        SetRow { key: "{row.code}", row, onopen }
                    }
                }
            }
        }
    }
}

/// One set's row; a tap calls `onopen` with its code.
#[component]
fn SetRow(row: Row, onopen: EventHandler<String>) -> Element {
    let code = row.code.clone();
    rsx! {
        Pressable {
            class: "card-row deck-row set-row",
            onpress: move |()| onopen.call(code.clone()),
            div { class: "deck-list-row",
                span { class: "set-row-symbol",
                    SetSymbol { icon: row.icon_svg_uri }
                }
                div { class: "deck-row-text",
                    h2 { class: "font-light text-base tracking-wide deck-list-name", "{row.name}" }
                    div { class: "deck-row-chips",
                        if row.previewing {
                            span { class: "stat-chip stat-chip-warning set-row-previews", {set_list::PREVIEWS} }
                        }
                        span { class: "stat-chip stat-chip-p3", "{row.code_label}" }
                        if let Some(date) = row.date {
                            span { class: "stat-chip stat-chip-muted", "{date}" }
                        }
                        span { class: "stat-chip", "{row.count}" }
                    }
                }
            }
        }
    }
}

/// The chip ghosts of each ghost row: the code, the date and the count.
const GHOST_ROWS: [[&str; 3]; 6] = [
    ["sm", "lg", "md"],
    ["sm", "lg", "md"],
    ["sm", "lg", "sm"],
    ["sm", "lg", "md"],
    ["sm", "lg", "md"],
    ["sm", "lg", "sm"],
];

/// The list while the catalog loads: one open year group with ghost rows, from the live classes, the header's text drawn invisible.
#[component]
fn SetListGhost() -> Element {
    rsx! {
        div { class: "card-group deck-group set-year",
            div { class: "card-group-header group-collapsible expanded skeleton-deck-list-header ghost-box",
                span { class: "card-row-arrow", "\u{25b8}" }
                span { "2026 (00)" }
            }
            div { class: "collapsible open",
                div { class: "collapsible-inner",
                    for (i, chips) in GHOST_ROWS.iter().enumerate() {
                        div { key: "{i}", class: "card-row deck-row set-row",
                            div { class: "deck-list-row",
                                span { class: "skeleton-bar set-row-symbol set-row-symbol-ghost" }
                                div { class: "deck-row-text",
                                    div { class: "skeleton-bar skeleton-deck-list-title" }
                                    div { class: "deck-row-chips",
                                        for (j, size) in chips.iter().enumerate() {
                                            div { key: "{j}", class: "skeleton-bar skeleton-chip skeleton-chip-{size}" }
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
