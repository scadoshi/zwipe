//! What a dock's Reset filter x goes by: when a filter counts as on, and what clearing it keeps.

use zwipe_core::domain::card::search_card::card_filter::CardSortKey;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::Format;
use zwipe_ui::filter::AddContext;
use zwipe_ui::filter::draft::{self, ResetRule};

fn commander() -> AddContext {
    AddContext {
        format: Some(Format::Commander),
        has_commander: true,
        lands_at_target: true,
        ..AddContext::default()
    }
}

#[test]
fn a_plain_reset_keeps_only_the_price_currency() {
    let mut filter = CardQueryBuilder::with_name_contains("elf");
    filter.set_price_currency(PriceCurrency::Eur);
    filter.set_sort(CardSortKey::Name);
    let blank = draft::plain_reset(&filter);
    assert!(blank.is_empty() && blank.sort().is_none(), "{blank:?}");
    assert_eq!(blank.price_currency(), Some(PriceCurrency::Eur));
}

#[test]
fn a_deck_s_own_defaults_and_a_sort_are_no_filter() {
    let deck = commander();
    let mut filter = CardQueryBuilder::new();
    deck.apply_deck_context(&mut filter);
    filter.set_sort(CardSortKey::Name);
    assert!(!deck.filter_on(&filter), "{filter:?}");
    assert!(deck.shows_dot(&filter), "the sort still lights the dot");
}

#[test]
fn clearing_add_s_filter_turns_it_off_and_keeps_the_deck_s_defaults() {
    let deck = commander();
    let mut fresh = CardQueryBuilder::new();
    deck.apply_deck_context(&mut fresh);
    let mut filter = fresh.clone();
    filter.set_name_contains("elf");
    assert!(deck.filter_on(&filter), "{filter:?}");
    let cleared = draft::cleared(&ResetRule::AddSearch(deck.clone()), &filter);
    assert_eq!(cleared.as_ref(), Some(&fresh));
    assert!(
        !deck.filter_on(&fresh),
        "the x goes once the filter is clear"
    );
}
