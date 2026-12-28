//! The Sets page's list: a section per release year on the page color, a window-wide rule between years, each year folding its set rows. A row is a filled squircle with the set's symbol, its name and a line of filled fact chips (the Previews mark, the code, the release date and the card count). Over the years sits the search with the Year button beside it, which opens the year popout out of itself. The ghost is the same shapes with nothing in them.

use dioxus::prelude::*;
use zwipe_ui::screens::set_list::{self, Action, Body, Listing, Row, Year, YearChoice};

use crate::icons::{DockIcon, FUNNEL};
use crate::popout::{Align, Popout, use_popout};
use crate::{
    Chip, GhostText, GroupFold, NoMatch, PickerSearch, Pressable, ScreenLoadFailed, ScreenTitle,
    SetSymbol, use_overlay_back_action,
};

/// The empty search's button, which empties the field.
const CLEAR_SEARCH: &str = "Clear search";

/// The page's search field.
const SEARCH_ID: &str = "set-search";

/// The controls' row: Guides' filter row, the search at its width with the year controls after it
/// on the same line, the controls dropping under the search together when the line cannot hold both.
const FILTER_ROW: &str = "guide-filter set-filter";

/// The search field's class, Guides' own.
const FILTER_FIELD: &str = "guide-search-input";

/// The Sets page below its header, for `body`: the ghost, the failure with Retry, the empty line, or the search and the year controls over the years, the Year popout out while `years_open`, the search's text in `search`. Every tap goes to `on_action`. `class` is the client's column class.
#[component]
pub fn SetList(
    body: Body,
    class: String,
    years_open: Signal<bool>,
    mut search: Signal<String>,
    on_action: EventHandler<Action>,
    #[props(default)] href: Option<Callback<String, String>>,
) -> Element {
    rsx! {
        div { class: "set-list {class}", "data-cursor-grid": "",
            match body {
                Body::Loading => rsx! {
                    ControlsGhost {}
                    SetListGhost {}
                },
                Body::Failed(line) => rsx! {
                    ScreenLoadFailed { message: line, on_retry: move |()| on_action.call(Action::Retry) }
                },
                Body::Empty(line) => rsx! {
                    div { class: "message-empty", span { class: "set-note", {line} } }
                },
                Body::Years(Listing { years, picked, choices, searching }) => rsx! {
                    PickerSearch {
                        id: SEARCH_ID,
                        name: set_list::SEARCH_PLACEHOLDER,
                        query: search,
                        row: FILTER_ROW,
                        field: FILTER_FIELD,
                        div { class: "set-controls",
                            YearControls { open: years_open, picked, choices, on_action }
                        }
                    }
                    if searching && years.is_empty() {
                        NoMatch { message: set_list::NO_MATCH, clear: CLEAR_SEARCH, on_clear: move |()| search.set(String::new()) }
                    }
                    for year in years {
                        SetYear {
                            key: "{year.heading}",
                            year,
                            ontoggle: move |heading| on_action.call(Action::Toggle(heading)),
                            onopen: move |code| on_action.call(Action::Open(code)),
                            href,
                        }
                    }
                },
            }
        }
    }
}

/// The Year popout, as the popout shell runs it: it drops from the Year button, which stays shown
/// and lit, lined up on its left edge, and takes the focus to its first year chip. Its x and the
/// click-away layer close it at a tap, so years toggle with it open.
const YEARS_POPOUT: Popout = Popout {
    id: "set-year-popout",
    action: "set-year",
    dock: "",
    body: ".set-year-body",
    closers: ".set-year-close, .set-year-backdrop",
    align: Align::Start,
    drop: true,
    focus: ".set-year-choices > .chip",
};

/// The year controls beside the search: the Year button, which drops the popout of every year and
/// stays lit while it is out, then a chip per picked year whose × takes it off, or [`set_list::ALL_YEARS`] when
/// none is. The popout stays mounted while closed, so it can run back into the button.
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
            class: if open() { "tag-chip set-year-open picked" } else { "tag-chip set-year-open" },
            "data-action": YEARS_POPOUT.action,
            "aria-expanded": if open() { "true" } else { "false" },
            onclick: move |_| open.toggle(),
            DockIcon { path: FUNNEL }
            {set_list::YEARS_TITLE}
        }
        if all_picked {
            span { class: "set-year-all", {set_list::ALL_YEARS} }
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
                div { class: "set-year-body",
                    div { class: "hint-head",
                        h2 { class: "hint-title", {set_list::YEARS_TITLE} }
                        button {
                            r#type: "button",
                            class: "hint-close set-year-close",
                            "aria-label": "Close",
                            onclick: move |_| close.call(()),
                            "\u{00d7}"
                        }
                    }
                    div { class: "set-year-choices scroll-fade-y",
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

/// Hands the focus on when the picked-year chip labeled `__LABEL__` goes while it holds it: to the
/// next picked chip, else the one before, else the Year button, once the page has redrawn.
const FOCUS_AFTER_REMOVE_JS: &str = "(() => { const chips = [...document.querySelectorAll('.tag-chip.picked[aria-label^=\"Remove \"]')]; const at = chips.findIndex((c) => c.getAttribute('aria-label') === __LABEL__); if (at < 0 || document.activeElement !== chips[at]) return; const next = chips[at + 1] || chips[at - 1]; const label = next ? next.getAttribute('aria-label') : null; requestAnimationFrame(() => requestAnimationFrame(() => { const to = (label && [...document.querySelectorAll('.tag-chip.picked')].find((c) => c.getAttribute('aria-label') === label)) || document.querySelector('.set-year-open'); if (to) to.focus({ preventScroll: true }); })); })()";

/// A picked year's chip on the page: a button that takes the year off, handing the focus on.
#[component]
fn PickedYear(heading: String, on_action: EventHandler<Action>) -> Element {
    let year = heading.clone();
    let label = format!("Remove {heading}");
    rsx! {
        button {
            r#type: "button",
            class: "tag-chip picked",
            "aria-label": "{label}",
            onclick: move |_| {
                document::eval(&FOCUS_AFTER_REMOVE_JS.replace("__LABEL__", &format!("{label:?}")));
                on_action.call(Action::PickYear(year.clone()));
            },
            "{heading}"
            span { class: "set-year-x", "aria-hidden": "true" }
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
fn SetYear(
    year: Year,
    ontoggle: EventHandler<String>,
    onopen: EventHandler<String>,
    href: Option<Callback<String, String>>,
) -> Element {
    let count = year.rows.len();
    let heading = year.heading.clone();
    rsx! {
        GroupFold {
            title: year.heading,
            count,
            open: year.expanded,
            on_toggle: move |()| ontoggle.call(heading.clone()),
            class: "set-year row-enter",
            div { class: "set-rows",
                for row in year.rows {
                    SetRow { key: "{row.code}", row, onopen, href }
                }
            }
        }
    }
}

/// One set's row; opening it calls `onopen` with its code. With `href` it is a link to the set's
/// page, so it opens in a new tab and answers Enter; a plain click still goes through `onopen`.
#[component]
fn SetRow(
    row: Row,
    onopen: EventHandler<String>,
    href: Option<Callback<String, String>>,
) -> Element {
    let code = row.code.clone();
    let id = set_list::stop_id(&row.code).map(|id| id.to_string());
    let body = rsx! {
        span { class: "set-row-symbol",
            SetSymbol { icon: row.icon_svg_uri.clone() }
        }
        div { class: "set-row-text",
            h3 { "{row.name}" }
            SetFacts { row }
        }
    };
    match href {
        Some(href) => rsx! {
            a {
                class: "card-row set-row",
                href: href.call(code.clone()),
                "data-row": id,
                onclick: move |evt| {
                    let modifiers = evt.modifiers();
                    if !modifiers.intersects(Modifiers::CONTROL | Modifiers::META | Modifiers::SHIFT | Modifiers::ALT) {
                        evt.prevent_default();
                        onopen.call(code.clone());
                    }
                },
                {body}
            }
        },
        None => rsx! {
            Pressable {
                class: "card-row set-row",
                row: id,
                onpress: move |()| onopen.call(code.clone()),
                {body}
            }
        },
    }
}

/// The class of a set's read-only fact chip.
const FACT: &str = "stat-chip stat-chip-muted";

/// A set's facts as filled read-only chips: the Previews mark as an info chip, then the code,
/// the release date and the card count in the muted one.
#[component]
pub fn SetFacts(row: Row) -> Element {
    rsx! {
        div { class: "set-row-chips",
            if row.previewing {
                span { class: "stat-chip", {set_list::PREVIEWS} }
            }
            span { class: FACT, "{row.code_label}" }
            if let Some(date) = row.date {
                span { class: FACT, "{date}" }
            }
            span { class: FACT, "{row.count}" }
        }
    }
}

/// A set page's title while the catalog loads: a bar about a set's name long, with the page's `?`
/// after it.
#[component]
pub fn SetTitleGhost(#[props(default)] on_hint: Option<Callback<()>>) -> Element {
    rsx! {
        ScreenTitle { title: "\u{a0}".repeat(GHOST_NAME_CHARS), on_hint, ghost: true }
    }
}

/// A set's facts ([`SetFacts`]) while the catalog loads, as empty chips.
#[component]
pub fn SetFactsGhost() -> Element {
    rsx! {
        div { class: "set-row-chips", "aria-hidden": "true",
            for chars in GHOST_FACTS {
                span { key: "{chars}", class: "{FACT} ghost-box", GhostText { chars } }
            }
        }
    }
}

/// The set page title's ghost width in characters, about a set's name.
const GHOST_NAME_CHARS: usize = 16;

/// The controls while the catalog loads: the search and its label, then the Year button and the two picked year
/// chips the page opens on beside it, as shapes.
#[component]
fn ControlsGhost() -> Element {
    rsx! {
        div { class: FILTER_ROW, "aria-hidden": "true",
            span { class: "chip-row-label ghost-box", "Search" }
            div { class: "input-clear-wrap",
                div { class: "{FILTER_FIELD} skeleton-bar dict-skeleton-search" }
            }
            div { class: "set-controls",
                span { class: "skeleton-bar tag-chip-ghost" }
                span { class: "skeleton-bar tag-chip-ghost" }
                span { class: "skeleton-bar tag-chip-ghost" }
            }
        }
    }
}

/// The fact chips' widths in characters while the catalog loads: a code, a date and a card count.
const GHOST_FACTS: [u16; 3] = [3, 10, 9];

/// How many ghost rows the list draws while the catalog loads.
const GHOST_ROWS: usize = 6;

/// The list while the catalog loads: one open year with ghost rows, each a symbol square, a name
/// bar and the row's fact chips as empty chips.
#[component]
fn SetListGhost() -> Element {
    rsx! {
        section { class: "set-year", "aria-hidden": "true",
            div { class: "skeleton-bar tag-chip-ghost" }
            div { class: "set-rows",
                for i in 0..GHOST_ROWS {
                    div { key: "{i}", class: "set-row",
                        span { class: "set-row-symbol skeleton-bar" }
                        div { class: "set-row-text",
                            span { class: "skeleton-bar set-ghost-name" }
                            div { class: "set-row-chips",
                                for chars in GHOST_FACTS {
                                    span { key: "{chars}", class: "{FACT} ghost-box", GhostText { chars } }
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

    #[test]
    fn a_set_page_loading_shows_its_title_and_facts_as_shapes_in_their_own_elements() {
        let mut dom = VirtualDom::new(|| {
            rsx! {
                SetTitleGhost {}
                SetFactsGhost {}
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains(r#"<h1 class="screen-title-text"><span class="skeleton-bar ghost-text""#),
            "the title's own heading, holding a bar: {html}"
        );
        assert!(html.contains(r#"class="set-row-chips""#), "{html}");
        assert_eq!(html.matches("ghost-box").count(), 3, "{html}");
    }
}
