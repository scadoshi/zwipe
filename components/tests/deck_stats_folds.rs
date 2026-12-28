//! A deck page's folds, loading and loaded: the stats and nothing on the deck itself, whose name
//! and facts are in the head. A fold key the page has no fold for changes nothing.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers: a failed read fails the test"
)]

use std::collections::HashSet;

use components::{DeckStats, Targets};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::deck_metrics::DeckMetrics;
use zwipe_core::domain::deck::{Board, DeckCard, DeckEntry, Quantity};
use zwipe_ui::deck::view::StatsProfile;

/// A real card as the API serves it, shared with zwipe-ui's tests.
const CARD_JSON: &str = include_str!("../../zwipe-ui/src/test_support/card.json");

/// The metrics of a deck that holds one card.
fn metrics() -> DeckMetrics {
    let card: Card = serde_json::from_str(CARD_JSON).unwrap();
    let deck_card = DeckCard {
        deck_id: Uuid::nil(),
        scryfall_data_id: card.scryfall_data.id,
        oracle_id: Uuid::nil(),
        quantity: Quantity::new(1).unwrap(),
        board: Board::Deck,
        finish: CardFinish::Nonfoil,
        mvp_at: None,
        flagged: false,
    };
    DeckMetrics::from_entries(&[DeckEntry { card, deck_card }])
}

/// The stats with `shut` folded, loading or loaded.
fn stats(shut: &[&str], loaded: bool) -> String {
    #[component]
    fn Host(shut: HashSet<String>, loaded: bool) -> Element {
        let folded = use_signal(|| shut);
        let currency = use_signal(PriceCurrency::default);
        rsx! {
            DeckStats {
                stats: loaded.then(StatsProfile::default),
                metrics: loaded.then(metrics),
                land_target: None,
                targets: if loaded { Targets::Loaded(Vec::new()) } else { Targets::Loading },
                currency,
                folded,
                loading: !loaded,
            }
        }
    }
    let shut = shut.iter().map(|key| (*key).to_owned()).collect();
    let mut dom = VirtualDom::new_with_props(Host, HostProps { shut, loaded });
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

#[test]
fn a_fold_key_the_page_has_no_fold_for_changes_nothing() {
    for loaded in [false, true] {
        for gone in ["Profile", "Distributions", "Draw odds"] {
            assert_eq!(stats(&[gone], loaded), stats(&[], loaded), "{gone}");
        }
        assert_ne!(stats(&["Budget"], loaded), stats(&[], loaded), "a real key");
    }
}

#[test]
fn the_loaded_folds_run_from_targets_to_budget_and_the_ghosts_match_them() {
    let html = stats(&[], true);
    let at = |title: &str| html.find(&format!(">{title}<")).unwrap();
    let titles = ["Targets", "Mana", "Cards", "Budget"];
    assert!(titles.map(at).is_sorted(), "{html}");
    let heads = |html: &str| html.matches("deck-fold-head group-head").count();
    assert_eq!(heads(&html), titles.len(), "{html}");
    assert_eq!(heads(&stats(&[], false)), titles.len());
}
