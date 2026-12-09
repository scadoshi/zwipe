//! One command-zone field of the deck form: its label row with Filter and Swipe, its search, and
//! the results in the flow under it.

use dioxus::prelude::*;
use zwipe_core::domain::card::Card;
use zwipe_ui::deck::form::Slot;
use zwipe_ui::screens::deck_form::{self as model, Action, Results, State};

use super::OptionButton;
use crate::ClearWrap;
use crate::hint::HintButton;

/// The input's id for `slot`.
fn input_id(slot: Slot) -> &'static str {
    match slot {
        Slot::Commander => "commander",
        Slot::Partner => "partner_commander",
        Slot::Background => "background",
        Slot::SignatureSpell => "signature_spell",
    }
}

/// The result an arrow key lights next among `len`, from `at`: down runs on and wraps to the
/// first, up runs back and wraps to the last.
fn step(at: usize, len: usize, key: &Key) -> Option<usize> {
    let last = len.checked_sub(1)?;
    if *key == Key::ArrowDown {
        Some(if at >= last { 0 } else { at.saturating_add(1) })
    } else if *key == Key::ArrowUp {
        Some(if at == 0 || at > last {
            last
        } else {
            at.saturating_sub(1)
        })
    } else {
        None
    }
}

/// The card Enter picks: the lit result, or the top one. `None` while nothing is found, so
/// Enter does nothing.
fn enter_pick(results: Option<&Results>, at: usize) -> Option<Card> {
    let Some(Results::Found(cards)) = results else {
        return None;
    };
    cards.get(at).or_else(|| cards.first()).cloned()
}

/// One command-zone field, eased open and shut as the format calls for it; a shut one is inert,
/// so Tab passes over it. The arrow keys light a result and Enter picks it; Enter never sends
/// the form from here, so it marks `enter_taken` for the form's submit to pass over. With
/// `tap_clears`, a tap on the input clears its card.
#[component]
pub(super) fn SlotField(
    slot: Slot,
    model: ReadSignal<State>,
    on_action: EventHandler<Action>,
    on_swipe: EventHandler<Slot>,
    tap_clears: bool,
    mut enter_taken: Signal<bool>,
) -> Element {
    let state = model.read();
    let show = state.shows(slot);
    let label = state.label(slot);
    let filter_on = state.filter_on(slot);
    let has_card = state.values().slot(slot).is_some();
    let results = state.results(slot);
    let display = state.display(slot).to_owned();
    let has_query = state.has_query(slot);
    let topic = state.hint(slot);
    drop(state);
    let mut lit = use_signal(|| 0_usize);
    let found = match &results {
        Some(Results::Found(cards)) => cards.len(),
        Some(Results::Searching | Results::Empty) | None => 0,
    };
    let id = input_id(slot);
    rsx! {
        div {
            class: if show { "collapsible open" } else { "collapsible" },
            inert: (!show).then_some(true),
            div { class: "collapsible-inner form-field",
                div { class: "label-row",
                    label { class: "label", r#for: id, {label} }
                    HintButton { topic }
                    OptionButton { on: filter_on, onclick: move |()| on_action.call(Action::ToggleFilter(slot)), {model::FILTER} }
                    OptionButton { on: false, onclick: move |()| on_swipe.call(slot), {model::SWIPE} }
                }
                // The × clears what the box shows: the search typed, or the card picked.
                ClearWrap {
                    filled: has_query || has_card,
                    on_clear: move |()| {
                        on_action.call(if has_query { Action::ClearSearch(slot) } else { Action::ClearSlot(slot) });
                    },
                    input { class: "input",
                        id,
                        r#type: "text",
                        placeholder: model::NOT_SET,
                        value: "{display}",
                        autocapitalize: "none",
                        autocorrect: "off",
                        spellcheck: "false",
                        onclick: move |_| {
                            if tap_clears {
                                on_action.call(Action::TapInput(slot));
                            }
                        },
                        oninput: move |event| {
                            lit.set(0);
                            on_action.call(Action::Type { slot, text: event.value() });
                        },
                        onkeydown: move |event: KeyboardEvent| {
                            let key = event.key();
                            if let Some(next) = step(lit(), found, &key) {
                                event.prevent_default();
                                lit.set(next);
                            } else if key == Key::Enter {
                                event.prevent_default();
                                enter_taken.set(true);
                                // Bound first, so the model's read ends before the pick writes it.
                                let pick = enter_pick(model.peek().results(slot).as_ref(), lit());
                                if let Some(card) = pick {
                                    on_action.call(Action::PickResult { slot, card: Box::new(card) });
                                }
                            }
                        },
                    }
                }
                if let Some(results) = results {
                    div { class: "search-float-anchor search-float-flow",
                        div { class: "search-float-results",
                            match results {
                                Results::Searching => rsx! {
                                    div { class: "chip-unselected search-float-chip", {model::SEARCHING} }
                                },
                                Results::Empty => rsx! {
                                    div { class: "chip-unselected search-float-chip", {model::NO_RESULTS} }
                                },
                                Results::Found(cards) => rsx! {
                                    for (i, card) in cards.into_iter().enumerate() {
                                        div {
                                            key: "{card.scryfall_data.id}",
                                            class: if i == lit() { "chip-unselected search-float-chip lit" } else { "chip-unselected search-float-chip" },
                                            "aria-selected": i == lit(),
                                            style: "animation-delay: {i * 40}ms, {250 + i * 40}ms;",
                                            onclick: move |_| on_action.call(Action::PickResult { slot, card: Box::new(card.clone()) }),
                                            "{card.scryfall_data.name}"
                                        }
                                    }
                                },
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
    use super::*;

    #[test]
    fn the_arrows_wrap_and_other_keys_step_nothing() {
        assert_eq!(step(0, 3, &Key::ArrowDown), Some(1));
        assert_eq!(step(2, 3, &Key::ArrowDown), Some(0));
        assert_eq!(step(0, 3, &Key::ArrowUp), Some(2));
        assert_eq!(step(1, 3, &Key::ArrowUp), Some(0));
        assert_eq!(step(0, 0, &Key::ArrowDown), None, "no results, no light");
        assert_eq!(step(0, 3, &Key::Enter), None);
    }

    #[test]
    fn enter_picks_the_lit_result_or_does_nothing() {
        let json = include_str!("../../../zwipe-ui/src/test_support/card.json");
        let mut first: Card = serde_json::from_str(json).expect("the fixture card parses");
        first.scryfall_data.name = "First".to_owned();
        let mut second = first.clone();
        second.scryfall_data.name = "Second".to_owned();
        let found = Results::Found(vec![first, second]);
        let name = |at| enter_pick(Some(&found), at).map(|c| c.scryfall_data.name);
        assert_eq!(name(1).as_deref(), Some("Second"));
        assert_eq!(name(0).as_deref(), Some("First"));
        assert_eq!(
            name(9).as_deref(),
            Some("First"),
            "a stale light takes the top"
        );
        assert!(enter_pick(Some(&Results::Searching), 0).is_none());
        assert!(enter_pick(Some(&Results::Empty), 0).is_none());
        assert!(enter_pick(None, 0).is_none());
    }
}
