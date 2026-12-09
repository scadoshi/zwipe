//! The deck page's folds while the deck loads, in the loaded folds' own blocks: Profile and the
//! stats as flat group heads, so the loaded page lands on them without moving.

use dioxus::prelude::*;

use crate::GhostText;

/// Budget's rows while it loads, each its label's and value's widths in ch.
const BUDGET_ROWS: [(u16, u16); 2] = [(11, 9), (18, 6)];

/// Profile's rows while it loads, a Commander deck's Name, Cards, Format and Commander, each its
/// label's and value's widths in ch.
const PROFILE_ROWS: [(u16, u16); 4] = [(4, 12), (5, 2), (6, 9), (9, 16)];

/// A [`crate::DeckFold`] while it loads: the arrow, a title `chars` wide and at the head's end
/// `accessory`, else a `?` when `hint`, over the body, shut when `folded`. `class` joins the
/// panel's own classes. It does nothing.
#[component]
pub fn DeckFoldGhost(
    chars: usize,
    #[props(default, into)] class: String,
    #[props(default = true)] hint: bool,
    #[props(default)] folded: bool,
    #[props(default)] accessory: Option<Element>,
    children: Element,
) -> Element {
    let shape = if folded {
        "deck-fold folded"
    } else {
        "deck-fold"
    };
    let classes = if class.is_empty() {
        shape.to_owned()
    } else {
        format!("{shape} {class}")
    };
    rsx! {
        div { class: classes, "aria-hidden": "true",
            div { class: "deck-fold-head group-head",
                div { class: "group-heading",
                    span { class: "deck-fold-toggle",
                        span { class: "card-row-arrow ghost-box", "\u{25b8}" }
                        span { class: "skeleton-bar ghost-text", style: "width: {chars}ch;" }
                        // Holds the title's text line.
                        span { "\u{200b}" }
                    }
                }
                if let Some(accessory) = accessory {
                    div { class: "deck-fold-accessory", {accessory} }
                } else if hint {
                    div { class: "deck-fold-accessory",
                        span { class: "info-button ghost-box", "?" }
                    }
                }
            }
            div { class: "deck-fold-body",
                div { class: "deck-fold-inner", {children} }
            }
        }
    }
}

/// One info row while it loads: its label `label` wide, then its value `value` wide.
#[component]
fn InfoRowGhost(label: u16, value: u16) -> Element {
    rsx! {
        div { class: "settings-row",
            span { class: "settings-row-label", GhostText { chars: label } }
            span { class: "info-row-value", GhostText { chars: value } }
        }
    }
}

/// Profile while the deck loads: its head over a Commander deck's four rows, shut when `folded`.
#[component]
pub fn DeckProfileGhost(folded: bool) -> Element {
    rsx! {
        DeckFoldGhost { chars: 7, hint: false, folded,
            div { class: "deck-stat-body",
                for (i, (label, value)) in PROFILE_ROWS.into_iter().enumerate() {
                    InfoRowGhost { key: "{i}", label, value }
                }
            }
        }
    }
}

/// The stats while the cards load: Budget with its currency chips over its two rows, open when
/// `budget_open`, then Distributions, Mana and Draw odds with its `?`, shut.
#[component]
pub fn DeckStatsGhost(budget_open: bool) -> Element {
    rsx! {
        DeckFoldGhost {
            chars: 6,
            folded: !budget_open,
            accessory: rsx! {
                div { class: "chip-row", style: "margin-bottom:0;",
                    for i in 0..3 {
                        span {
                            key: "{i}",
                            class: if i == 0 { "chip selected ghost-box" } else { "chip ghost-box" },
                            style: "line-height: normal;",
                            GhostText { chars: 3 }
                        }
                    }
                }
            },
            div { class: "deck-stat-body",
                for (i, (label, value)) in BUDGET_ROWS.into_iter().enumerate() {
                    InfoRowGhost { key: "{i}", label, value }
                }
            }
        }
        for (i, chars) in [13usize, 4, 9].into_iter().enumerate() {
            DeckFoldGhost { key: "{i}", chars, hint: i == 2, folded: true }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stats_ghost_is_four_flat_heads_with_no_words() {
        let mut dom = VirtualDom::new(|| rsx! { DeckStatsGhost { budget_open: true } });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert_eq!(
            html.matches(r#"class="deck-fold-head group-head""#).count(),
            4,
            "{html}"
        );
        assert!(!html.contains("border"), "no box: {html}");
        assert!(!html.contains("<h2"), "no heading words yet: {html}");
    }
}
