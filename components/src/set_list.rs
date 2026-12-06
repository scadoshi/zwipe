//! The Sets page's list, drawn the way the deck list draws decks: a collapsible group per release year, each set a row with its symbol where a deck's art leads, its name, then its chips (the Previews badge, the code, the release date and the card count). Over the years sits the Year control, which opens the year picker. The ghost is the same boxes with nothing in them.

use dioxus::prelude::*;
use zwipe_ui::screens::set_list::{self, Action, Body, Listing, Row, Year, YearChoice};

use crate::icons::{DockIcon, FUNNEL};
use crate::popout::{Align, Popout, use_popout};
use crate::{Chip, LoadFailed, Panel, PickerSearch, Pressable, SetSymbol, use_overlay_back_action};

/// The page's search field.
const SEARCH_ID: &str = "set-search";

/// The controls' row: Guides' filter row, the search at its width with the year chips after it on
/// the same line, wrapping as Guides' tags do.
const FILTER_ROW: &str = "guide-filter set-filter";

/// The search field's class, Guides' own.
const FILTER_FIELD: &str = "guide-search-input";

/// The Sets page below its header, for `body`: the ghost, the failure with Retry, the empty line, or the search and the Year row over the years, the Year popout out while `years_open`, the search's text in `search`. Every tap goes to `on_action`. `class` is the client's column class.
#[component]
pub fn SetList(
    body: Body,
    class: String,
    years_open: Signal<bool>,
    search: Signal<String>,
    on_action: EventHandler<Action>,
) -> Element {
    rsx! {
        div { class: "flex-col deck-list-stack set-list {class}", "data-cursor-grid": "",
            match body {
                Body::Loading => rsx! {
                    ControlsGhost {}
                    SetListGhost {}
                },
                Body::Failed(line) => rsx! {
                    LoadFailed { message: line, on_retry: move |()| on_action.call(Action::Retry) }
                },
                Body::Empty(line) => rsx! {
                    div { class: "message-empty", span { class: "chip-note", {line} } }
                },
                Body::Years(Listing { years, picked, choices, searching }) => rsx! {
                    PickerSearch {
                        id: SEARCH_ID,
                        placeholder: set_list::SEARCH_PLACEHOLDER,
                        query: search,
                        row: FILTER_ROW,
                        field: FILTER_FIELD,
                        YearControls { open: years_open, picked, choices, on_action }
                    }
                    if searching && years.is_empty() {
                        div { class: "message-empty", span { class: "chip-note", {set_list::NO_MATCH} } }
                    }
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

/// The Year popout, as the popout shell runs it: it opens out of the Year chip, lined up on its
/// left edge. Only the click-away layer closes it at a tap, so years toggle with it open.
const YEARS_POPOUT: Popout = Popout {
    id: "set-year-popout",
    action: "set-year",
    dock: "",
    body: ".send-to-body",
    closers: ".set-year-backdrop",
    align: Align::Start,
};

/// The year controls after the search on its row: the Year chip, which opens the popout of every year out of itself, then a chip per picked year whose × takes it off, or [`set_list::ALL_YEARS`] when none is. The popout stays mounted while closed, so it can run back into the chip.
#[component]
fn YearControls(
    open: Signal<bool>,
    picked: Vec<String>,
    choices: Vec<YearChoice>,
    on_action: EventHandler<Action>,
) -> Element {
    let close = use_callback(move |()| open.set(false));
    let layer = use_overlay_back_action(open.into(), close);
    use_popout(YEARS_POPOUT, open.into(), "");
    let z = layer().map(|z| format!("--overlay-z: {z};"));
    let all_picked = picked.is_empty();
    rsx! {
            button {
                r#type: "button",
                class: "chip set-year-open",
                "data-action": YEARS_POPOUT.action,
                "aria-expanded": if open() { "true" } else { "false" },
                onclick: move |_| open.toggle(),
                DockIcon { path: FUNNEL }
                {set_list::YEARS_TITLE}
            }
            if all_picked {
                span { class: "chip-unselected", {set_list::ALL_YEARS} }
            }
            for heading in picked {
                PickedYear { key: "{heading}", heading, on_action }
            }
            div { class: if open() { "set-year-layer nav-dropdown-open" } else { "set-year-layer" }, style: z,
                if open() {
                    div { class: "nav-dropdown-backdrop set-year-backdrop", onclick: move |_| close.call(()) }
                }
                div {
                    id: YEARS_POPOUT.id,
                    class: "popout set-year-popout",
                    role: "dialog",
                    "aria-label": set_list::YEARS_TITLE,
                    "aria-hidden": if open() { "false" } else { "true" },
                    Panel {
                        class: "send-to-body",
                        title: set_list::YEARS_TITLE.to_owned(),
                        div { class: "send-to-list set-year-choices",
                            Chip {
                                selected: all_picked,
                                onclick: move |_| on_action.call(Action::AllYears),
                                {set_list::ALL_YEARS}
                            }
                            for choice in choices {
                                YearChip { key: "{choice.heading}", choice, on_action }
                            }
                        }
                    }
                }
            }
    }
}

/// A picked year's chip on the page, its × taking the year off.
#[component]
fn PickedYear(heading: String, on_action: EventHandler<Action>) -> Element {
    let year = heading.clone();
    rsx! {
        div { class: "chip selected flex items-center gap-05",
            "{heading}"
            button {
                r#type: "button",
                class: "chip-remove",
                "aria-label": "Remove {heading}",
                onclick: move |_| on_action.call(Action::PickYear(year.clone())),
                "\u{00d7}"
            }
        }
    }
}

/// One year's chip in the popout, toggling the year on the page.
#[component]
fn YearChip(choice: YearChoice, on_action: EventHandler<Action>) -> Element {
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
            row: set_list::stop_id(&row.code).map(|id| id.to_string()),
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

/// The picked year chips the ghost draws: the newest year and the one previewing ahead of it, as
/// the page opens on most of the year.
const GHOST_PICKED: [&str; 2] = ["2027", "2026"];

/// The search row while the catalog loads, from the live classes: the label chip, the field's box,
/// the Year chip and the picked year chips, their text kept for size and drawn invisible.
#[component]
fn ControlsGhost() -> Element {
    rsx! {
        div { class: FILTER_ROW, "aria-hidden": "true",
            span { class: "stat-chip stat-chip-p1 chip-row-label ghost-box", "Search" }
            div { class: "input-clear-wrap",
                input {
                    class: "{FILTER_FIELD} ghost-box",
                    r#type: "text",
                    tabindex: "-1",
                    readonly: true,
                    disabled: true,
                }
            }
            button {
                r#type: "button",
                class: "chip set-year-open ghost-box",
                tabindex: "-1",
                DockIcon { path: FUNNEL }
                {set_list::YEARS_TITLE}
            }
            for heading in GHOST_PICKED {
                div { key: "{heading}", class: "chip selected flex items-center gap-05 ghost-box",
                    "{heading}"
                    button { r#type: "button", class: "chip-remove", tabindex: "-1", "\u{00d7}" }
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
