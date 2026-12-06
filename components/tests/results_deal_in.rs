//! A results page's next page deals its cards in from below, a little apart: the grid marks each
//! card of the page that just landed with its place in that page, which the Magic sheet's deal
//! staggers by. The rules that move it, and fade it in only under reduced motion, are in
//! `magic_rules.rs`.

#![expect(clippy::panic, reason = "a test: a missing part fails the test")]

use components::CardResultsGrid;
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;

/// A real card as the API serves it, shared with zwipe-ui's tests.
fn card() -> Card {
    let json = include_str!("../../zwipe-ui/src/test_support/card.json");
    serde_json::from_str(json).unwrap_or_else(|e| panic!("the fixture card: {e}"))
}

#[test]
fn the_grid_marks_the_newest_page_s_cards_with_their_place_in_it() {
    fn app() -> Element {
        let card = card();
        let cards: Vec<Card> = (1..=3_u128)
            .map(|n| {
                let mut card = card.clone();
                card.scryfall_data.id = Uuid::from_u128(n);
                card
            })
            .collect();
        rsx! {
            CardResultsGrid { title: None, cards, on_select: |_| {}, dealt_from: Some(1) }
        }
    }
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    let (_, grid) = html
        .split_once(r#"class="deck-stacks card-list-results""#)
        .unwrap_or_else(|| panic!("the grid: {html}"));
    let dealt: Vec<&str> = grid
        .match_indices(r#"class="card-list-dealt""#)
        .map(|(at, _)| grid.get(at..).unwrap_or_default())
        .collect();
    assert_eq!(
        dealt.len(),
        2,
        "the second page's two cards deal in: {grid}"
    );
    for (n, card) in dealt.iter().enumerate() {
        let (tag, _) = card.split_once('>').unwrap_or_default();
        assert!(
            tag.contains(&format!(r#"style="--deal-n: {n}""#)),
            "card {n} of the page: {tag}"
        );
    }
    let (first, _) = grid
        .split_once(r#"class="card-list-dealt""#)
        .unwrap_or_default();
    assert!(
        !first.contains("--deal-n"),
        "the first page's card stays put: {first}"
    );
}
