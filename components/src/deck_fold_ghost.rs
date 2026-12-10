//! The deck page's folds while the deck loads, in the loaded folds' own blocks: Profile and the
//! stats as flat group heads, so the loaded page lands on them without moving.

use dioxus::prelude::*;

use crate::{CardRowGhost, GhostText, HeadingLevel};

/// Budget's rows while it loads, each its label's and value's widths in ch.
const BUDGET_ROWS: [(u16, u16); 2] = [(11, 9), (18, 6)];

/// Profile's rows while it loads, a Commander deck's Name, Cards, Format and Commander, each its
/// label's and value's widths in ch.
const PROFILE_ROWS: [(u16, u16); 4] = [(4, 12), (5, 2), (6, 9), (9, 16)];

/// A [`crate::DeckFold`] while it loads: the arrow, a title `chars` wide and at the head's end
/// `accessory`, else a `?` when `hint`, over the body, shut when `folded`. `class` joins the
/// panel's own classes and `level` picks the head's, as a fold's. It does nothing. A ghost's title
/// has no words yet, so it is no heading.
#[component]
pub fn DeckFoldGhost(
    chars: usize,
    #[props(default, into)] class: String,
    #[props(default = true)] hint: bool,
    #[props(default)] folded: bool,
    #[props(default)] accessory: Option<Element>,
    #[props(default)] level: HeadingLevel,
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
/// card rows' ghosts.
#[component]
pub fn DeckBandsGhost() -> Element {
    rsx! {
        for (i, rows) in BAND_ROWS.into_iter().enumerate() {
            DeckFoldGhost { key: "{i}", chars: 12, hint: false,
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
    fn the_loading_stats_are_four_flat_heads_with_budget_open_over_its_rows() {
        let html = loading(first_folded());
        assert_eq!(
            html.matches(r#"class="deck-fold-head group-head""#).count(),
            4,
            "{html}"
        );
        assert_eq!(
            html.matches(r#"class="deck-fold folded""#).count(),
            3,
            "{html}"
        );
        assert!(
            html.starts_with(r#"<div class="deck-fold" aria-hidden"#),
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
        let mut shut = first_folded();
        shut.insert("Budget".to_owned());
        let html = loading(shut);
        assert_eq!(
            html.matches(r#"class="deck-fold folded""#).count(),
            4,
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
    fn the_side_column_ghosts_mana_before_distributions() {
        fn render(order: crate::StatsOrder) -> String {
            #[component]
            fn Host(order: crate::StatsOrder) -> Element {
                let folded = use_signal(first_folded);
                let currency = use_signal(PriceCurrency::default);
                rsx! { DeckStats { stats: None, metrics: None, land_target: None, currency, folded, loading: true, order } }
            }
            let mut dom = VirtualDom::new_with_props(Host, HostProps { order });
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        }
        // The folds' title bars, Mana's 4ch wide and Distributions' 13ch, after Budget's rows.
        let at =
            |html: &str, chars: u16| html.rfind(&format!("width: {chars}ch")).expect("the bar");
        let side = render(crate::StatsOrder::ManaFirst);
        assert!(
            at(&side, 4) < at(&side, 13),
            "Mana, then Distributions: {side}"
        );
        let phone = render(crate::StatsOrder::DistributionsFirst);
        assert!(
            at(&phone, 13) < at(&phone, 4),
            "Distributions, then Mana: {phone}"
        );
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
            4,
            "{html}"
        );
    }
}
