//! Loading skeletons for the deck screens.

use components::ColorBarsGhost;
use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::colors::Color;

use super::collapsible_section::{HEADER_STYLE, TITLE_GROUP_STYLE, card_style};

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

/// A [`CollapsibleSection`](super::collapsible_section::CollapsibleSection)
/// while its screen loads: the same card and header, the title a ghost bar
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

/// The suggested commanders' profile sections while the first load is in
/// flight: Colors open on its ghost bars, then Summary and the two chart
/// sections closed, each the live section's box with its title and "?" as
/// ghosts.
#[component]
pub(crate) fn BuilderProfileSkeleton() -> Element {
    rsx! {
        SectionGhost { chars: 6, open: true, hint: true, ColorBarsGhost {} }
        SectionGhost { chars: 7, open: false, hint: false }
        SectionGhost { chars: 10, open: false, hint: true }
        SectionGhost { chars: 11, open: false, hint: true }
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

/// A `chip-row` with fixed labels while its screen loads: the label chip in
/// its p1 tint, then each of `chips`. Every chip is the live chip's own box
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
            span { class: "stat-chip stat-chip-p1 chip-row-label ghost-box",
                span { {label} }
            }
            for (i, (selected, chip)) in chips.into_iter().map(|c| (matches!(c, ChipGhost::Selected(_)), c)).enumerate() {
                button {
                    key: "{i}",
                    r#type: "button",
                    class: if selected { "chip selected ghost-box" } else { "chip ghost-box" },
                    tabindex: "-1",
                    match chip {
                        ChipGhost::Text(words) | ChipGhost::Selected(words) => rsx! { span { {words} } },
                        ChipGhost::Pip(color) => rsx! {
                            i { class: "ms ms-{color.to_short_name().to_lowercase()} ms-cost" }
                        },
                    }
                }
            }
            {trailing}
        }
    }
}

/// The Quick add row while its screen loads: the label chip, empty at its
/// live size, and the compact input as an empty bordered box.
#[component]
pub(crate) fn QuickAddSkeleton(label: &'static str) -> Element {
    rsx! {
        div { class: "chip-row",
            span { class: "stat-chip stat-chip-p1 chip-row-label ghost-box",
                span { {label} }
            }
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

/// The create and edit deck form while the deck loads: the Profile, Budget
/// and Tags panels' outlines with their fields ghosted at the live form's
/// heights, so the swap doesn't jump.
#[component]
pub(crate) fn EditDeckSkeleton() -> Element {
    rsx! {
        div { class: "skeleton-edit-deck",
            // Profile: Deck name / Format / Commander as label + input, then
            // Power level as label + the five wrapped picker chips.
            div { class: "form-panel",
                SkeletonPanelHeader {}
                div { class: "skeleton-edit-deck-fields",
                    for i in 0..3 {
                        div { key: "{i}", class: "skeleton-edit-deck-field",
                            div { class: "skeleton-bar skeleton-edit-deck-label" }
                            div { class: "skeleton-edit-deck-input",
                                div { class: "skeleton-bar skeleton-edit-deck-value" }
                            }
                        }
                    }
                    div { class: "skeleton-edit-deck-field",
                        div { class: "skeleton-bar skeleton-edit-deck-label" }
                        div { class: "skeleton-edit-deck-chips",
                            for i in 0..5 {
                                div { key: "{i}", class: "skeleton-bar skeleton-chip skeleton-chip-lg" }
                            }
                        }
                    }
                }
            }
            // Budget: Land target as label + the -/value/+ stepper row, then
            // Price target as label + currency chips + the target input.
            div { class: "form-panel",
                SkeletonPanelHeader {}
                div { class: "skeleton-edit-deck-fields",
                    div { class: "skeleton-edit-deck-field",
                        div { class: "skeleton-bar skeleton-edit-deck-label" }
                        div { class: "skeleton-edit-deck-chips",
                            for i in 0..3 {
                                div { key: "{i}", class: "skeleton-bar skeleton-chip skeleton-chip-sm" }
                            }
                        }
                    }
                    div { class: "skeleton-edit-deck-field",
                        div { class: "skeleton-bar skeleton-edit-deck-label" }
                        div { class: "skeleton-edit-deck-chips",
                            for i in 0..3 {
                                div { key: "{i}", class: "skeleton-bar skeleton-chip skeleton-chip-sm" }
                            }
                        }
                        div { class: "skeleton-edit-deck-input",
                            div { class: "skeleton-bar skeleton-edit-deck-value" }
                        }
                    }
                }
            }
            // Tags: Deck tags and Oracle tags as label + bordered box of
            // chips, then Other tags as label + five chips of varying sizes.
            div { class: "form-panel",
                SkeletonPanelHeader {}
                div { class: "skeleton-edit-deck-fields",
                    for i in 0..2 {
                        div { key: "{i}", class: "skeleton-edit-deck-field",
                            div { class: "skeleton-bar skeleton-edit-deck-label" }
                            div { class: "skeleton-edit-deck-chipbox",
                                div { class: "skeleton-bar skeleton-chip skeleton-chip-md" }
                                div { class: "skeleton-bar skeleton-chip skeleton-chip-sm" }
                                div { class: "skeleton-bar skeleton-chip skeleton-chip-md" }
                                div { class: "skeleton-bar skeleton-chip skeleton-chip-sm" }
                            }
                        }
                    }
                    div { class: "skeleton-edit-deck-field",
                        div { class: "skeleton-bar skeleton-edit-deck-label" }
                        div { class: "skeleton-edit-deck-chips",
                            div { class: "skeleton-bar skeleton-chip skeleton-chip-md" }
                            div { class: "skeleton-bar skeleton-chip skeleton-chip-sm" }
                            div { class: "skeleton-bar skeleton-chip skeleton-chip-lg" }
                            div { class: "skeleton-bar skeleton-chip skeleton-chip-sm" }
                            div { class: "skeleton-bar skeleton-chip skeleton-chip-xl" }
                        }
                    }
                }
            }
        }
    }
}

/// A form panel's title bar while it loads: one bar centered on it.
#[component]
fn SkeletonPanelHeader() -> Element {
    rsx! {
        div { class: "skeleton-card-header",
            div { class: "skeleton-bar skeleton-section-label" }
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

/// A deck row ghost's chips after its pips: the card count in the bare chip's tone, the price,
/// the format, then the commander's name, each as `(tone class, words as wide as a loaded
/// chip's)`, so they wrap where a loaded row's do.
const DECK_ROW_GHOST_CHIPS: [(&str, &str); 4] = [
    ("", "100 cards"),
    ("stat-chip-money", "$000.00"),
    ("stat-chip-p3", "Commander"),
    ("stat-chip-p3", "Atraxa, Praetors' Voice"),
];

/// The deck list ghost's names, each its words' widths in characters, varied so the list reads
/// like real mixed decks, each wrapping to two lines on a phone as a commander deck's name does.
const DECK_LIST_GHOST_NAMES: [&[u8]; 5] = [
    &[11, 10, 6, 2],
    &[7, 3, 9, 8],
    &[8, 2, 3, 8, 2],
    &[9, 6, 10],
    &[5, 7, 4, 9],
];

#[component]
pub(crate) fn DeckListSkeleton() -> Element {
    rsx! {
        // The same DOM the loaded list renders: the "All" group container, its
        // collapsible header, and deck rows inside, built from the live
        // classes (`card-group`, `card-group-header`, `collapsible`,
        // `card-row`, `deck-list-row`) rather than skeleton lookalikes, so the
        // two can't drift apart. The header is its live box with the arrow
        // and "All" drawn invisible, and the console above ghosts in the
        // list screen.
        div { class: "card-group deck-group",
            div { class: "card-group-header group-collapsible expanded skeleton-deck-list-header ghost-box",
                span { class: "card-row-arrow", "\u{25b8}" }
                span { "All (0)" }
            }
            div { class: "collapsible open",
                div { class: "collapsible-inner",
                    for (i , words) in DECK_LIST_GHOST_NAMES.into_iter().enumerate() {
                        div { key: "{i}", class: "card-row deck-row",
                            // One tile, like the live one: art, then the name
                            // with the chips flowing after it beside the art.
                            div { class: "deck-list-row",
                                div { class: "skeleton-bar skeleton-deck-list-art" }
                                div { class: "deck-row-text",
                                    h2 { class: "font-light text-base tracking-wide deck-list-name",
                                        for (j , chars) in words.iter().enumerate() {
                                            span { key: "{j}", class: "skeleton-bar ghost-text", style: "width: {chars}ch;" }
                                            " "
                                        }
                                    }
                                    div { class: "deck-row-chips",
                                        span { class: "identity-pips ghost-box",
                                            i { class: "ms ms-w ms-cost" }
                                            i { class: "ms ms-u ms-cost" }
                                        }
                                        for (tone , words) in DECK_ROW_GHOST_CHIPS {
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
    use dioxus::dioxus_core::NoOpMutations;

    use super::*;

    #[test]
    fn the_decks_ghost_shows_five_decks() {
        assert_eq!(DECK_LIST_GHOST_NAMES.len(), 5, "five ghost decks");
        let html = render(DeckListSkeleton);
        assert_eq!(html.matches("skeleton-deck-list-art").count(), 5, "{html}");
    }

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
