//! The Sets page's list, drawn the way the deck list draws decks: a collapsible group per release year, each set a row with its symbol where a deck's art leads, its name, then its chips (the Previews badge, the code, the release date and the card count). The ghost is the same boxes with nothing in them.

use dioxus::prelude::*;
use zwipe_ui::screens::set_list::{self, Action, Body, Row, Year};

use crate::{LoadFailed, Pressable, SetSymbol};

/// The Sets page below its header, for `body`: the ghost, the failure with Retry, the empty line, or the years. Every tap goes to `on_action`. `class` is the client's column class.
#[component]
pub fn SetList(body: Body, class: String, on_action: EventHandler<Action>) -> Element {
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
                Body::Years(years) => rsx! {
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
