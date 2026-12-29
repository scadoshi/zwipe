//! The deck page's folds while the deck loads, in the loaded folds' own blocks: the stats
//! as flat group heads, so the loaded page lands on them without moving.

use dioxus::prelude::*;

use crate::type_icon::TypeIconGhost;
use crate::{CardRowGhost, GhostText, HeadingLevel};

/// Budget's rows while it loads, each its label's and value's widths in ch.
const BUDGET_ROWS: [(u16, u16); 2] = [(11, 9), (18, 6)];

/// A [`crate::DeckFold`] while it loads: the arrow, a title `chars` wide and at the head's end
/// `accessory`, else a `?` when `hint`, over the body, shut when `folded`. `class` joins the
/// panel's own classes, `type_icon` leaves an icon's room before the title and `level` picks the head's, as a fold's. It does nothing. A ghost's title
/// has no words yet, so it is no heading.
#[component]
pub fn DeckFoldGhost(
    chars: usize,
    #[props(default, into)] class: String,
    #[props(default = true)] hint: bool,
    #[props(default)] folded: bool,
    #[props(default)] accessory: Option<Element>,
    #[props(default)] level: HeadingLevel,
    #[props(default)] type_icon: bool,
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
            div { class: if level == HeadingLevel::Sub { "deck-fold-head" } else { "deck-fold-head group-head" },
                div { class: "group-heading",
                    span { class: "deck-fold-toggle",
                        crate::FoldCaret { class: "ghost-box" }
                        if type_icon {
                            TypeIconGhost {}
                        }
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
            span { class: "settings-row-value", GhostText { chars: value } }
        }
    }
}

/// Budget while it loads: its head with the currency chips over its two rows, shut when
/// `folded`.
#[component]
pub(crate) fn BudgetGhost(folded: bool) -> Element {
    rsx! {
        DeckFoldGhost {
            chars: 6,
            folded,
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
    }
}

/// Ghost rows in each band while a deck's cards load: the Commander band's one, then a full
/// group.
const BAND_ROWS: [usize; 2] = [1, 5];

/// A deck's card groups while they load, as the loaded bands are: each a fold's head over its
/// card rows' ghosts, with a type icon's room before every name but the Commander's while the deck
/// is grouped `by_type`.
#[component]
pub fn DeckBandsGhost(#[props(default)] by_type: bool) -> Element {
    rsx! {
        for (i, rows) in BAND_ROWS.into_iter().enumerate() {
            DeckFoldGhost { key: "{i}", chars: 12, hint: false, type_icon: by_type && i > 0,
                div { class: "deck-band-rows",
                    for r in 0..rows {
                        CardRowGhost { key: "{r}" }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;

    use super::*;
    use crate::{DeckStats, first_folded};

    /// Every chart fold shut, Budget left open.
    fn charts_shut() -> HashSet<String> {
        ["Mana", "Cards"].into_iter().map(String::from).collect()
    }

    /// The stats while nothing has loaded, with `folded` shut.
    fn loading(folded: HashSet<String>) -> String {
        loading_with(folded, None)
    }

    /// The stats while nothing has loaded, with `folded` shut and a land target already known.
    fn loading_with(folded: HashSet<String>, land_target: Option<i32>) -> String {
        #[component]
        fn Host(folded: HashSet<String>, land_target: Option<i32>) -> Element {
            let folded = use_signal(|| folded);
            let currency = use_signal(PriceCurrency::default);
            rsx! { DeckStats { stats: None, metrics: None, land_target, currency, folded, loading: true } }
        }
        let mut dom = VirtualDom::new_with_props(
            Host,
            HostProps {
                folded,
                land_target,
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_loading_stats_are_three_flat_heads_with_budget_open_over_its_rows() {
        let html = loading(charts_shut());
        assert_eq!(
            html.matches(r#"class="deck-fold-head group-head""#).count(),
            3,
            "{html}"
        );
        assert_eq!(
            html.matches(r#"class="deck-fold folded""#).count(),
            2,
            "{html}"
        );
        assert!(
            html.contains(r#"<div class="deck-fold" aria-hidden"#),
            "Budget open: {html}"
        );
        assert_eq!(
            html.matches(r#"class="settings-row""#).count(),
            BUDGET_ROWS.len(),
            "{html}"
        );
        assert_eq!(html.matches("chip selected ghost-box").count(), 1, "{html}");
        let words: String = html
            .split('<')
            .filter_map(|tag| tag.split_once('>').map(|(_, text)| text))
            .filter(|text| !matches!(*text, "?" | "\u{25b8}" | "\u{200b}"))
            .collect();
        assert!(words.trim().is_empty(), "no words: {words}");
        assert!(!html.contains("<h2") && !html.contains("border"), "{html}");
    }

    #[test]
    fn a_shut_budget_loads_shut_and_a_loaded_deck_draws_no_ghosts() {
        let mut shut = charts_shut();
        shut.insert("Budget".to_owned());
        let html = loading(shut);
        assert_eq!(
            html.matches(r#"class="deck-fold folded""#).count(),
            3,
            "{html}"
        );
        let mut dom = VirtualDom::new(|| {
            let folded = use_signal(first_folded);
            let currency = use_signal(PriceCurrency::default);
            rsx! { DeckStats { stats: None, metrics: None, land_target: None, currency, folded } }
        });
        dom.rebuild_in_place();
        assert!(!dioxus_ssr::render(&dom).contains("ghost"));
    }

    #[test]
    fn the_stats_ghost_mana_before_cards() {
        let mut dom = VirtualDom::new(|| {
            let folded = use_signal(first_folded);
            let currency = use_signal(PriceCurrency::default);
            rsx! { DeckStats { stats: None, metrics: None, land_target: None, currency, folded, loading: true } }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        // The folds' title bars, Mana's 4ch wide and Cards' 5ch.
        let at = |chars: u16| html.find(&format!("width: {chars}ch")).expect("the bar");
        assert!(at(4) < at(5), "Mana, then Cards: {html}");
    }

    #[test]
    fn a_known_land_target_draws_one_mana_fold_while_loading() {
        let html = loading_with(first_folded(), Some(36));
        assert!(
            !html.contains(">Mana<"),
            "no real Mana fold over its ghost: {html}"
        );
        assert_eq!(
            html.matches(r#"class="deck-fold-head group-head""#).count(),
            3,
            "{html}"
        );
    }
}
