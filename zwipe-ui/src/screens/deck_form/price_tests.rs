//! Price target's mark: when it shows, what Save does over it, and when it goes.

use zwipe_core::http::helpers::Patch;

use super::*;
use crate::filter::sections::NumberField;
use crate::test_support::deck_profile;

/// A Create form named and otherwise empty, with `text` typed in the price box.
fn create_with(text: &str) -> State {
    let mut state = State::new();
    let _ = state.update(Action::Load(Open::Create { seed: None }));
    let _ = state.update(Action::SetName("Atraxa".to_owned()));
    type_price(&mut state, text);
    state
}

/// An Edit form on a deck whose saved price target is 50.
fn edit() -> State {
    let mut profile = deck_profile("Atraxa");
    profile.price_target = Some(50.0);
    let mut state = State::new();
    let effects = state.update(Action::Load(Open::Edit(profile.id)));
    let Some(ticket) = effects.iter().find_map(|effect| {
        if let Effect::FetchDeck { ticket, .. } = effect {
            Some(*ticket)
        } else {
            None
        }
    }) else {
        panic!("Edit fetches its deck: {effects:?}");
    };
    let _ = state.update(Action::Loaded {
        ticket,
        profile: Box::new(profile),
    });
    assert_eq!(state.values().price_text, "50");
    state
}

fn type_price(state: &mut State, text: &str) {
    let _ = state.update(Action::TypePrice(text.to_owned()));
}

/// The price target Create sends for `text`.
fn created_price(text: &str) -> Option<f64> {
    let effects = create_with(text).update(Action::Save);
    let [Effect::CreateDeck { request, .. }] = effects.as_slice() else {
        panic!("{text:?} saves: {effects:?}");
    };
    request.price_target
}

#[test]
fn the_form_and_the_filter_say_the_same_line() {
    assert_eq!(form::BAD_PRICE, "Enter a price like 2.50");
    assert_eq!(NumberField::PriceMin.hint(), form::BAD_PRICE);
    assert_eq!(NumberField::PriceMax.hint(), form::BAD_PRICE);
}

#[test]
fn a_bad_price_is_marked_on_leaving_the_box() {
    for bad in ["1.2.3", "2..5", "."] {
        let mut state = create_with(bad);
        assert_eq!(state.price_error(), None, "{bad:?} while still typing");
        let _ = state.update(Action::LeavePrice);
        assert_eq!(state.price_error(), Some(form::BAD_PRICE), "{bad:?}");
        assert!(!state.submit_held(), "Save stays on, to show the line");
    }
}

#[test]
fn the_mark_goes_once_the_text_is_a_number_or_empty() {
    for good in ["1.2", "0", ""] {
        let mut state = create_with("1.2.3");
        let _ = state.update(Action::LeavePrice);
        type_price(&mut state, "1.2.4");
        assert!(state.price_error().is_some(), "another bad price keeps it");
        type_price(&mut state, good);
        assert_eq!(state.price_error(), None, "{good:?}");
        type_price(&mut state, "1.2.3");
        assert_eq!(state.price_error(), None, "typing again, after {good:?}");
    }
    let mut state = create_with("1.2.3");
    let _ = state.update(Action::LeavePrice);
    let _ = state.update(Action::ClearPrice);
    assert_eq!(state.price_error(), None, "the box's ×");
}

#[test]
fn save_over_a_bad_price_marks_it_and_sends_nothing() {
    let mut state = create_with("1.2.3");
    for _ in 0..2 {
        let effects = state.update(Action::Save);
        assert!(
            matches!(effects.as_slice(), [Effect::ShowPriceError]),
            "{effects:?}"
        );
        assert_eq!(state.price_error(), Some(form::BAD_PRICE));
        assert!(!state.is_saving());
    }
    assert_eq!(state.values().price_text, "1.2.3", "the text stays");

    type_price(&mut state, "12.50");
    let effects = state.update(Action::Save);
    let [Effect::CreateDeck { request, .. }] = effects.as_slice() else {
        panic!("a fixed price saves: {effects:?}");
    };
    assert_eq!(request.price_target, Some(12.5));
}

#[test]
fn a_held_save_on_edit_keeps_the_saved_target() {
    let mut state = edit();
    type_price(&mut state, "1.2.3");
    let _ = state.update(Action::SetName("Atraxa again".to_owned()));
    let effects = state.update(Action::Save);
    assert!(
        matches!(effects.as_slice(), [Effect::ShowPriceError]),
        "{effects:?}"
    );

    type_price(&mut state, "50");
    let effects = state.update(Action::Save);
    let [Effect::UpdateDeck { request, .. }] = effects.as_slice() else {
        panic!("the new name saves: {effects:?}");
    };
    assert_eq!(request.price_target, Patch::Unchanged);
}

#[test]
fn enter_marks_a_bad_price_beside_a_missing_or_bad_name() {
    for name in ["", "   "] {
        let mut state = create_with("1.2.3");
        let _ = state.update(Action::SetName(name.to_owned()));
        let _ = state.update(Action::Save);
        assert!(state.price_error().is_some(), "named {name:?}");
        assert!(!state.is_saving());
    }
}

#[test]
fn empty_and_zero_still_mean_no_target() {
    assert_eq!(created_price(""), None);
    assert_eq!(created_price("0"), None);
    assert_eq!(created_price("2.50"), Some(2.5));
    for none in ["", "0"] {
        let mut state = edit();
        type_price(&mut state, none);
        let _ = state.update(Action::LeavePrice);
        assert_eq!(state.price_error(), None, "{none:?}");
        let effects = state.update(Action::Save);
        let [Effect::UpdateDeck { request, .. }] = effects.as_slice() else {
            panic!("{none:?} saves: {effects:?}");
        };
        assert_eq!(request.price_target, Patch::Set(None), "{none:?} clears it");
    }
}
