//! Pieces of a loading skeleton that stand in for the screens' own
//! elements: a line of text, a `?`, a section of an accordion, a fold. A line
//! of text is a ghost bar in the element that holds it; a control is its own
//! box as a `ghost-box`, pulsing with its content drawn invisible, so each
//! keeps the element's size and place.

pub use components::GhostText;
use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::colors::Color;

/// The line height of a button, which a ghost of one takes itself, being no control.
const BUTTON_LINE: &str = "line-height: normal;";

/// The word widths, in ch, a [`GhostWords`] cycles through.
const GHOST_WORD_CHARS: [u16; 9] = [5, 3, 7, 4, 6, 2, 8, 4, 5];

/// Running text about `chars` characters long, as word-sized bars that wrap
/// where the text's words would.
#[component]
pub fn GhostWords(chars: u16) -> Element {
    let mut words = Vec::new();
    let mut total = 0u16;
    for width in GHOST_WORD_CHARS.iter().copied().cycle() {
        if total >= chars {
            break;
        }
        words.push(width);
        total = total.saturating_add(width).saturating_add(1);
    }
    rsx! {
        for (i, chars) in words.into_iter().enumerate() {
            GhostText { key: "{i}", chars }
            " "
        }
    }
}

/// The `?` beside a title or a column head.
#[component]
pub fn GhostHint() -> Element {
    rsx! {
        span { class: "info-button ghost-box", "?" }
    }
}

/// A chip whose label is `chars` wide: the chip's own box, its label drawn
/// invisible, in the selected chip's color when `selected`. `button` sets the
/// line height of the kit's `Chip`, a button. It does nothing.
#[component]
pub fn GhostChip(
    chars: u16,
    #[props(default)] button: bool,
    #[props(default)] selected: bool,
) -> Element {
    rsx! {
        div {
            class: if selected { "chip selected ghost-box" } else { "chip ghost-box" },
            style: if button { BUTTON_LINE } else { "" },
            GhostText { chars }
        }
    }
}

/// A [`CollapsibleSection`](super::section::CollapsibleSection): the arrow,
/// a title `chars` wide and at the header's end `accessory`, else a `?`
/// when `hint`, over the body, open when `open`.
#[component]
pub fn GhostSection(
    chars: u16,
    open: bool,
    #[props(default = true)] hint: bool,
    #[props(default)] accessory: Option<Element>,
    children: Element,
) -> Element {
    rsx! {
        div { class: if open { "web-section open" } else { "web-section" },
            div { class: "web-section-head",
                div { class: "web-section-title",
                    span { class: "card-row-arrow web-section-arrow ghost-box", "\u{25b8}" }
                    span { class: "settings-list-title", GhostText { chars } }
                }
                if let Some(accessory) = accessory {
                    div { class: "web-section-accessory", {accessory} }
                } else if hint {
                    div { class: "web-section-accessory", GhostHint {} }
                }
            }
            div { class: if open { "collapsible open" } else { "collapsible" },
                div { class: "collapsible-inner",
                    hr { class: "web-section-rule" }
                    div { class: "web-section-body", {children} }
                }
            }
        }
    }
}

/// A `DeckFold`: the arrow, a title `chars` wide and at the header's end
/// `accessory`, else a `?` when `hint`, over the body, shut when `folded`.
#[component]
pub fn GhostFold(
    chars: u16,
    #[props(default = true)] hint: bool,
    #[props(default)] folded: bool,
    #[props(default)] accessory: Option<Element>,
    children: Element,
) -> Element {
    rsx! {
        div { class: if folded { "deck-fold folded" } else { "deck-fold" },
            // The real fold's blocks, so the head lands at the same height.
            div { class: "deck-fold-head group-head",
                div { class: "group-heading",
                    span { class: "deck-fold-toggle",
                        span { class: "card-row-arrow ghost-box", "\u{25b8}" }
                        GhostText { chars }
                        // A zero-width space holds the title's text line.
                        span { "\u{200b}" }
                    }
                }
                if let Some(accessory) = accessory {
                    div { class: "deck-fold-accessory", {accessory} }
                } else if hint {
                    div { class: "deck-fold-accessory", GhostHint {} }
                }
            }
            div { class: "deck-fold-body",
                div { class: "deck-fold-inner", {children} }
            }
        }
    }
}

/// A bar chart whose rows lead with a chip (a card role, an oracle tag), in
/// `BarChart`'s chip grid: per row an empty chip whose label is that row's
/// `chips` wide, the track and the count, `suffixed` when the count carries
/// a `%`.
#[component]
pub fn GhostChipBars(chips: Vec<u16>, #[props(default)] suffixed: bool) -> Element {
    let count = if suffixed { "width:4ch;" } else { "width:3ch;" };
    rsx! {
        div { style: "display:flex;flex-direction:column;gap:var(--space-1);padding:0 var(--space-3);",
            div { style: "display:grid;grid-template-columns:fit-content(50%) minmax(0,1fr) auto;column-gap:var(--space-2);align-items:center;",
                for (i, chars) in chips.into_iter().enumerate() {
                    div { key: "{i}", style: "padding:var(--space-1) 0;text-align:right;",
                        GhostChip { chars, button: true }
                    }
                    div { class: "skeleton-bar chart-track" }
                    span { style: "{count}font-size:0.7rem;text-align:right;",
                        GhostText { chars: 2 }
                    }
                }
            }
        }
    }
}

/// A button whose label is `chars` wide, in the button's own box. It does
/// nothing.
#[component]
pub fn GhostButton(chars: u16) -> Element {
    rsx! {
        span { class: "btn-action ghost-box", style: BUTTON_LINE, GhostText { chars } }
    }
}

/// An icon button, in the button's own box. It does nothing.
#[component]
pub fn GhostIconButton() -> Element {
    rsx! {
        span { class: "btn-action btn-icon ghost-box" }
    }
}

/// A list row: its label `label` wide, then a value `value` wide.
#[component]
pub fn GhostInfoRow(label: u16, value: u16) -> Element {
    rsx! {
        div { class: "settings-row",
            span { class: "settings-row-label", GhostText { chars: label } }
            span { class: "info-row-value", GhostText { chars: value } }
        }
    }
}

/// A list row ending in a button: its label `label` wide, the button's
/// `button`.
#[component]
pub fn GhostActionRow(label: u16, button: u16) -> Element {
    rsx! {
        div { class: "settings-row",
            span { class: "settings-row-label", GhostText { chars: label } }
            div { class: "settings-row-value", GhostButton { chars: button } }
        }
    }
}

/// A list panel: its title `chars` wide, `header` at the title's end, over
/// its rows.
#[component]
pub fn GhostList(
    chars: u16,
    #[props(default)] class: Option<String>,
    #[props(default)] header: Option<Element>,
    children: Element,
) -> Element {
    let class = class.map_or_else(
        || "settings-list".to_owned(),
        |c| format!("settings-list {c}"),
    );
    rsx! {
        div { class,
            div { class: "settings-list-header",
                span { class: "settings-list-title", GhostText { chars } }
                {header}
            }
            {children}
        }
    }
}

/// A chip holding `color`'s mana pip, in the kit's `Chip` box, the pip faint in its color. It
/// does nothing.
#[component]
pub fn GhostPipChip(color: Color) -> Element {
    rsx! {
        div { class: "chip ghost-box", style: BUTTON_LINE, PipIcon { color } }
    }
}

/// `color`'s mana pip in a box of its own, faint in its color.
#[component]
pub fn GhostPip(color: Color) -> Element {
    rsx! {
        span { class: "ghost-box", PipIcon { color } }
    }
}

/// `color`'s mana symbol, which a `ghost-box` around it shows faint.
#[component]
fn PipIcon(color: Color) -> Element {
    let letter = color.to_short_name().to_lowercase();
    rsx! {
        i { class: "ms ms-{letter} ms-cost" }
    }
}

/// A row over colors: its tinted label `label` wide (`Show` by default),
/// `All`, selected, the first `pips` colors' pip chips in WUBRG order (all five by default), then
/// `Art` when `art`, then `trailing`.
#[component]
pub fn GhostShowRow(
    #[props(default = 4)] label: u16,
    #[props(default = 5)] pips: usize,
    #[props(default = true)] art: bool,
    #[props(default)] trailing: Option<Element>,
) -> Element {
    rsx! {
        div { class: "chip-row",
            span { class: "stat-chip stat-chip-p1 chip-row-label ghost-box", GhostText { chars: label } }
            GhostChip { chars: 3, button: true, selected: true }
            for color in Color::all().into_iter().take(pips) {
                GhostPipChip { key: "{color}", color }
            }
            if art {
                GhostChip { chars: 3, button: true }
            }
            {trailing}
        }
    }
}

/// A chip row: its tinted label `label` wide, then the kit's chips whose
/// labels are `chips` wide, the one at `selected` in the selected chip's
/// color, then `trailing`, with the loaded row's `class` beside `chip-row`.
#[component]
pub fn GhostChipRow(
    label: u16,
    chips: Vec<u16>,
    #[props(default)] selected: Option<usize>,
    #[props(default)] class: Option<String>,
    #[props(default)] trailing: Option<Element>,
) -> Element {
    let class = class.map_or_else(|| "chip-row".to_owned(), |c| format!("chip-row {c}"));
    rsx! {
        div { class,
            span { class: "stat-chip stat-chip-p1 chip-row-label ghost-box", GhostText { chars: label } }
            for (i, chars) in chips.into_iter().enumerate() {
                GhostChip { key: "{i}", chars, button: true, selected: selected == Some(i) }
            }
            {trailing}
        }
    }
}
