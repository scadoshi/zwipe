//! Loading skeletons for the deck screens.

use components::{CardListFoldGhost, ChipBarsGhost, ColorBarsGhost, TagTableGhost};
use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::colors::Color;

/// A section ghost's card style around `border`.
fn card_style(border: &str) -> String {
    format!(
        "width:100%;background:var(--bg-primary);box-shadow:var(--shadow-sm);border:1px solid {border};border-radius:var(--panel-radius);padding:var(--space-3) 0;display:flex;flex-direction:column;cursor:pointer;user-select:none;"
    )
}

/// The header row's style: the title group, then the accessory.
const HEADER_STYLE: &str =
    "display:flex;align-items:center;gap:var(--space-2);padding:0 var(--space-4);";

/// The title group's style: the arrow, the title and the badge.
const TITLE_GROUP_STYLE: &str =
    "display:flex;align-items:center;gap:var(--space-2);flex:1;min-width:0;";

/// The label and value widths, in ch, of Budget's ghost rows: Total price and Average card
/// price.
const BUDGET_ROWS: [(u8, u8); 2] = [(11, 9), (18, 6)];

/// The deck's stats while its cards load, in the loaded sections' own elements: Budget open,
/// its currency chips in the header over its two rows, then Distributions, Mana and Draw odds
/// shut in their own column. Each is the live section's height, so nothing under them moves
/// when the deck lands.
#[component]
pub(crate) fn DeckStatsSkeleton() -> Element {
    rsx! {
        SectionGhost { chars: 6, open: true, hint: false, accessory: rsx! { CurrencyChipsGhost {} },
            div { style: "display:flex;flex-direction:column;",
                for (i , (label , value)) in BUDGET_ROWS.into_iter().enumerate() {
                    div { key: "{i}", class: "settings-row",
                        span { class: "settings-row-label",
                            span { class: "skeleton-bar ghost-text", style: "width: {label}ch;" }
                        }
                        span { class: "info-row-value",
                            span { class: "skeleton-bar ghost-text", style: "width: {value}ch;" }
                        }
                    }
                }
            }
        }
        div { style: "display: flex; flex-direction: column; gap: var(--panel-gap);",
            SectionGhost { chars: 13, open: false, hint: false }
            SectionGhost { chars: 4, open: false, hint: false }
            SectionGhost { chars: 9, open: false, hint: true }
        }
    }
}

/// Budget's USD, EUR and TIX chips while the deck loads: each the live chip's box around a
/// ghost bar the width of its three letters, USD in the selected chip's color as it loads.
#[component]
fn CurrencyChipsGhost() -> Element {
    rsx! {
        div { class: "chip-row", style: "margin-bottom:0;",
            for i in 0..3 {
                // A chip is a button, whose line height is `normal`; the ghost
                // is no control, so it takes that line height itself.
                span {
                    key: "{i}",
                    class: if i == 0 { "chip selected ghost-box" } else { "chip ghost-box" },
                    style: "line-height: normal;",
                    span { class: "skeleton-bar ghost-text", style: "width: 3ch;" }
                }
            }
        }
    }
}

/// A collapsible card section while its screen loads: the card and header, the title a ghost bar
/// `chars` wide inside the title's own text line, the "?" a ghost of the
/// button when `hint`, `accessory` at the header's end where the live
/// section's controls sit, and `children` under the rule when `open`. Built
/// from the section's own styles, so the swap to the live section stays in
/// place.
#[component]
pub(crate) fn SectionGhost(
    chars: u8,
    open: bool,
    hint: bool,
    #[props(default)] accessory: Option<Element>,
    children: Element,
) -> Element {
    rsx! {
        div { style: card_style("var(--border-secondary)"), "aria-hidden": "true",
            div { style: HEADER_STYLE,
                div { style: TITLE_GROUP_STYLE,
                    span { class: "card-row-arrow ghost-box", "▸" }
                    span { class: "settings-list-title",
                        span { class: "skeleton-bar ghost-text", style: "width: {chars}ch;" }
                    }
                }
                // In a box of its own, as the live section holds its "?".
                if hint {
                    div { style: if open { "" } else { "visibility:hidden;" },
                        span { class: "info-button ghost-box", "?" }
                    }
                }
                if let Some(accessory) = accessory {
                    div { style: if open { "" } else { "visibility:hidden;" }, {accessory} }
                }
            }
            if open {
                div { class: "collapsible open",
                    div { class: "collapsible-inner",
                        hr { class: "collapsible-section-rule" }
                        div { class: "collapsible-section-body", {children} }
                    }
                }
            }
        }
    }
}

/// Playstyle's profile sections while the first load is in flight, each under its group head's
/// ghost and open, as the loaded ones are: Colors on its ghost bars, Summary on its rows, Card
/// roles on its chip bars and Oracle tags on its table.
#[component]
pub(crate) fn BuilderProfileSkeleton() -> Element {
    rsx! {
        CardListFoldGhost { chars: 6, hint: true, ColorBarsGhost {} }
        CardListFoldGhost { chars: 7,
            div { style: "display:flex;flex-direction:column;",
                for (i , (label , value)) in [(5, 2), (10, 4), (9, 4)].into_iter().enumerate() {
                    div { key: "{i}", class: "settings-row",
                        span { class: "settings-row-label",
                            span { class: "skeleton-bar ghost-text", style: "width: {label}ch;" }
                        }
                        span { class: "info-row-value",
                            span { class: "skeleton-bar ghost-text", style: "width: {value}ch;" }
                        }
                    }
                }
            }
        }
        CardListFoldGhost { chars: 10, hint: true,
            ChipBarsGhost { chips: vec![4, 4, 5, 5, 5, 5, 4, 5, 5, 5] }
        }
        CardListFoldGhost { chars: 11, hint: true, TagTableGhost {} }
    }
}

/// One chip in a [`ChipRowGhost`]: a chip of words, selected or not, or a chip holding one
/// color's pip.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ChipGhost {
    /// A chip whose label is these words.
    Text(String),
    /// A selected chip whose label is these words, in the selected chip's color.
    Selected(String),
    /// A chip holding this color's pip.
    Pip(Color),
}

impl ChipGhost {
    /// A chip of `words`, [`ChipGhost::Selected`] where the loaded chip will be selected.
    pub(crate) fn words(words: impl Into<String>, selected: bool) -> Self {
        if selected {
            Self::Selected(words.into())
        } else {
            Self::Text(words.into())
        }
    }
}

/// A `chip-row` with fixed labels while its screen loads: the plain label's
/// shape, then each of `chips`. Every chip is the live chip's own box
/// with its words or pip kept for their size and drawn invisible, so the
/// ghost row is the live row's size and its chips are empty. `trailing` ends
/// the row, as a control after the live row's chips does.
#[component]
pub(crate) fn ChipRowGhost(
    label: &'static str,
    chips: Vec<ChipGhost>,
    #[props(default)] trailing: Option<Element>,
) -> Element {
    rsx! {
        div { class: "chip-row", "aria-hidden": "true",
            span { class: "chip-row-label ghost-box", {label} }
            for (i, chip) in chips.into_iter().enumerate() {
                match chip {
                    ChipGhost::Text(words) => rsx! { components::ChipGhost { key: "{i}", label: words } },
                    ChipGhost::Selected(words) => rsx! { components::ChipGhost { key: "{i}", label: words, selected: true } },
                    ChipGhost::Pip(color) => rsx! {
                        button { key: "{i}", r#type: "button", class: "chip ghost-box", tabindex: "-1",
                            i { class: "ms ms-{color.to_short_name().to_lowercase()} ms-cost" }
                        }
                    },
                }
            }
            {trailing}
        }
    }
}

/// The Quick add row while its screen loads: the plain label's shape, and
/// the compact input as an empty bordered box.
#[component]
pub(crate) fn QuickAddSkeleton(label: &'static str) -> Element {
    rsx! {
        div { class: "chip-row",
            span { class: "chip-row-label ghost-box", {label} }
            div { class: "skeleton-input-compact" }
        }
    }
}

#[component]
pub(crate) fn DeckCardListSkeleton() -> Element {
    // Grouped rows only: the identity header ghosts in place in the view, and
    // the view swaps its quick add and chip rows for ghosts beside this.
    rsx! {
        div { class: "skeleton-card-list",
            div { class: "skeleton-card-group",
                div { class: "skeleton-card-group-header",
                    div { class: "skeleton-bar skeleton-card-bar-header" }
                }
                div { class: "skeleton-card-row",
                    div { class: "skeleton-bar skeleton-card-thumb" }
                    div { class: "skeleton-bar skeleton-card-bar-row" }
                }
            }
            div { class: "skeleton-card-group",
                div { class: "skeleton-card-group-header",
                    div { class: "skeleton-bar skeleton-card-bar-header skeleton-card-bar-header-wide" }
                }
                for i in 0..6 {
                    div { key: "{i}", class: "skeleton-card-row",
                        div { class: "skeleton-bar skeleton-card-thumb" }
                        div { class: "skeleton-bar skeleton-card-bar-row" }
                    }
                }
            }
        }
    }
}
/// The Profile ghost's rows, each its label's width and its value's words' widths, in ch: a
/// Commander deck's Name, Cards, Format and Commander, the name and the commander wrapping to two
/// lines as a commander's name does.
const PROFILE_ROWS: [(u8, &[u8]); 4] =
    [(4, &[7, 10, 7, 1]), (5, &[2]), (6, &[9]), (9, &[7, 10, 7])];

/// The Profile list while the deck loads, in the loaded list's own elements: its header, then a
/// Commander deck's four rows, each label and value a ghost bar inside the element that holds the
/// text. The rows are the loaded rows' height, so nothing under the list moves when the deck
/// lands.
#[component]
pub(crate) fn DeckProfileSkeleton() -> Element {
    rsx! {
        div { class: "settings-list", "aria-hidden": "true",
            div { class: "settings-list-header",
                span { class: "settings-list-title",
                    span { class: "skeleton-bar ghost-text", style: "width: 7ch;" }
                }
            }
            for (i , (label , value)) in PROFILE_ROWS.into_iter().enumerate() {
                div { key: "{i}", class: "settings-row",
                    span { class: "settings-row-label",
                        span { class: "skeleton-bar ghost-text", style: "width: {label}ch;" }
                    }
                    span { class: "info-row-value",
                        for (j , chars) in value.iter().enumerate() {
                            span { key: "{j}", class: "skeleton-bar ghost-text", style: "width: {chars}ch;" }
                            " "
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use dioxus::dioxus_core::NoOpMutations;

    use super::*;

    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dom.render_immediate(&mut NoOpMutations);
        dioxus_ssr::render(&dom)
    }

    /// `html` without its tags.
    fn text(html: &str) -> String {
        let mut out = String::new();
        let mut in_tag = false;
        for c in html.chars() {
            match c {
                '<' => in_tag = true,
                '>' => in_tag = false,
                c if !in_tag => out.push(c),
                _ => {}
            }
        }
        out
    }

    #[test]
    fn the_profile_ghost_is_the_loaded_profile_list_s_header_and_rows() {
        let html = render(|| rsx! { DeckProfileSkeleton {} });
        assert!(
            html.contains(r#"class="settings-list"#),
            "the loaded list's box: {html}"
        );
        assert_eq!(
            html.matches(r#"class="settings-list-header""#).count(),
            1,
            "the loaded header: {html}"
        );
        assert_eq!(
            html.matches(r#"class="settings-row""#).count(),
            4,
            "a Commander deck's Name, Cards, Format and Commander rows: {html}"
        );
        assert_eq!(html.matches(r#"class="settings-row-label""#).count(), 4);
        assert_eq!(html.matches(r#"class="info-row-value""#).count(), 4);
        assert!(
            !html.contains("skeleton-info"),
            "none of the short ghost rows: {html}"
        );
        assert!(
            text(&html).trim().is_empty(),
            "ghosts only, no words: {html}"
        );
    }

    #[test]
    fn the_stats_ghost_is_budget_open_over_the_three_shut_sections() {
        let html = render(|| rsx! { DeckStatsSkeleton {} });
        assert!(
            !html.contains("skeleton-info"),
            "none of the short ghost rows: {html}"
        );
        assert_eq!(
            html.matches("collapsible-section-rule").count(),
            1,
            "one open section, Budget: {html}"
        );
        assert_eq!(
            html.matches(r#"class="settings-row""#).count(),
            2,
            "Budget's Total price and Average card price rows: {html}"
        );
        assert_eq!(
            html.matches(r#"class="chip selected ghost-box""#).count(),
            1,
            "USD, selected as it loads: {html}"
        );
        assert_eq!(
            html.matches(r#"class="chip ghost-box""#).count(),
            2,
            "the EUR and TIX chips in Budget's header: {html}"
        );
        assert_eq!(
            html.matches(r#"class="card-row-arrow ghost-box""#).count(),
            4,
            "Budget, then Distributions, Mana and Draw odds shut: {html}"
        );
        assert!(
            text(&html).replace(['\u{25b8}', '?'], "").trim().is_empty(),
            "ghosts only, no words (the arrow and the hint's ? are drawn transparent): {html}"
        );
    }
}
