//! What a dock's Reset filter x goes by: when a filter counts as on, and what clearing it keeps.

use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_core::domain::card::search_card::card_filter::CardSortKey;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::Format;
use zwipe_ui::filter::AddContext;
use zwipe_ui::filter::draft::{self, ApplyOutcome, FilterDraft, ResetRule, SheetConfig};
use zwipe_ui::filter::fields::{self, Exactness, RangeGroup};
use zwipe_ui::filter::seeded::Seeded;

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

/// A deck led by a commander of `colors`, under its land target.
fn led_by(colors: &[Color]) -> AddContext {
    AddContext {
        colors: Some(colors.to_vec().into()),
        lands_at_target: false,
        ..commander()
    }
}

fn on_add(deck: &AddContext) -> SheetConfig {
    SheetConfig {
        validate: true,
        deck_format: deck.format,
        reset: ResetRule::AddSearch(deck.clone()),
        ..SheetConfig::default()
    }
}

#[test]
fn a_color_identity_the_user_changed_is_a_filter_and_reset_gives_the_deck_s_back() {
    use Color::{Green, White};
    for own in [&[Green][..], &[White, Green], &[]] {
        let deck = led_by(own);
        let fresh = deck.fresh_search();
        assert!(!deck.filter_on(&fresh), "{own:?}: the deck's own is none");
        let mut added = fresh.clone();
        fields::toggle_identity(&mut added, Exactness::Range, Color::Blue);
        let mut cleared = fresh.clone();
        RangeGroup::ColorIdentity.unset(&mut cleared);
        let mut exact = fresh.clone();
        fields::toggle_identity(&mut exact, Exactness::Exact, Color::Blue);
        for picked in [added, cleared, exact] {
            assert!(deck.filter_on(&picked), "{own:?} {picked:?}");
            let sheet = FilterDraft::new(&picked, on_add(&deck));
            assert!(!sheet.at_default(), "the drawer's Reset is on");
            let reset = draft::cleared(&ResetRule::AddSearch(deck.clone()), &picked);
            assert_eq!(reset.as_ref(), Some(&fresh), "{own:?}");
        }
    }
}

#[test]
fn a_color_taken_off_and_put_back_is_the_deck_s_own_again() {
    // Not in Color::all's order, as a commander's own identity can come.
    let deck = led_by(&[Color::Green, Color::White]);
    let mut filter = deck.fresh_search();
    fields::toggle_identity(&mut filter, Exactness::Range, Color::White);
    assert!(deck.filter_on(&filter));
    fields::toggle_identity(&mut filter, Exactness::Range, Color::White);
    assert!(!deck.filter_on(&filter), "{filter:?}");
}

#[test]
fn colors_picked_on_a_deck_with_no_commander_are_a_filter_that_deals() {
    let deck = AddContext {
        format: Some(Format::Modern),
        ..AddContext::default()
    };
    let mut filter = deck.fresh_search();
    assert!(!deck.filter_on(&filter));
    fields::toggle_identity(&mut filter, Exactness::Range, Color::White);
    assert!(deck.filter_on(&filter) && deck.serves(&filter));
}

/// With Synergy off nothing else counts as a filter, so the colors alone must carry Apply.
#[test]
fn apply_takes_a_color_change_with_synergy_off() {
    let modern = AddContext {
        format: Some(Format::Modern),
        ..AddContext::default()
    };
    for deck in [led_by(&[Color::Green]), modern] {
        let mut start = deck.fresh_search();
        start.set_synergy(false);
        let mut sheet = FilterDraft::new(&start, on_add(&deck));
        fields::toggle_identity(&mut sheet.draft, Exactness::Range, Color::White);
        let ApplyOutcome::Applied { toast, .. } = sheet.apply() else {
            panic!("refused on {deck:?}");
        };
        assert_eq!(toast.text, "Filter applied");
    }
}

#[test]
fn a_new_commander_brings_its_colors_only_where_the_user_picked_none() {
    let was = led_by(&[Color::Green]);
    let now = led_by(&[Color::Red]);
    let mut picked = was.fresh_search();
    fields::toggle_identity(&mut picked, Exactness::Range, Color::White);
    let kept = picked.clone();
    let _ = Seeded::first(was).moved_to(now.clone(), &mut picked);
    assert_eq!(picked, kept, "the user's colors stay");
    assert!(now.filter_on(&picked), "and the x with them");
    let reset = draft::cleared(&ResetRule::AddSearch(now.clone()), &picked);
    assert_eq!(reset, Some(now.fresh_search()), "back to the new colors");
}

/// A Modern deck with no commander at its land target.
fn modern_at_target() -> AddContext {
    AddContext {
        format: Some(Format::Modern),
        lands_at_target: true,
        ..AddContext::default()
    }
}

#[test]
fn a_deck_default_the_user_took_off_is_a_filter_and_reset_puts_it_back() {
    for deck in [commander(), modern_at_target()] {
        let fresh = deck.fresh_search();
        assert!(!deck.filter_on(&fresh), "{deck:?}");
        let mut any_format = fresh.clone();
        any_format.unset_legalities_contains_any();
        let mut with_lands = fresh.clone();
        with_lands.unset_card_type_excludes_any();
        for picked in [any_format, with_lands] {
            assert!(deck.filter_on(&picked), "{picked:?}");
            let mut sheet = FilterDraft::new(&fresh, on_add(&deck));
            sheet.draft = picked.clone();
            assert!(!sheet.at_default(), "the drawer's Reset is on");
            assert!(matches!(sheet.apply(), ApplyOutcome::Applied { .. }));
            let reset = draft::cleared(&ResetRule::AddSearch(deck.clone()), &picked);
            assert_eq!(reset.as_ref(), Some(&fresh));
        }
    }
}

/// Every card there is comes back from a search that narrows nothing.
#[test]
fn a_default_taken_off_alone_deals_nothing_without_a_commander() {
    let deck = modern_at_target();
    let mut filter = deck.fresh_search();
    filter.unset_legalities_contains_any();
    filter.unset_card_type_excludes_any();
    assert!(deck.filter_on(&filter) && !deck.serves(&filter));
    filter.set_name_contains("elf");
    assert!(deck.serves(&filter));
}

#[test]
fn a_deck_with_no_format_has_no_legality_to_clear() {
    let pile = AddContext::default();
    assert!(!pile.filter_on(&pile.fresh_search()));
}
