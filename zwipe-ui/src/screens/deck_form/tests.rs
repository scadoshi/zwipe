use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::legalities::LegalityKind;
use zwipe_core::domain::deck::{
    DeckOtherTag, DeckTagView, Format, MAX_DECK_TAGS, PowerLevel, TargetRole,
};
use zwipe_core::http::helpers::Patch;

use super::*;
use crate::test_support::{card, deck_profile};
use crate::toast::{NORMAL, QUICK};

/// A commander whose oracle text names `mate` as its partner.
fn partner_with(name: &str, mate: &str) -> Card {
    let mut card = card(name);
    card.scryfall_data.oracle_text = Some(format!("Partner with {mate}"));
    card
}

/// An open Create form with no seed.
fn create() -> State {
    let mut state = State::new();
    let _ = state.update(Action::Load(Open::Create { seed: None }));
    state
}

/// An Edit form whose deck fetch is out, with the ticket it holds.
fn edit_loading(deck_id: Uuid) -> (State, Ticket) {
    let mut state = State::new();
    let effects = state.update(Action::Load(Open::Edit(deck_id)));
    let [
        Effect::OfferHint(OneTimeHint::EditDeck),
        Effect::FetchDeck {
            ticket,
            deck_id: id,
        },
    ] = effects.as_slice()
    else {
        panic!("Edit fetches its deck: {effects:?}");
    };
    assert_eq!(*id, deck_id);
    (state, *ticket)
}

/// An Edit form loaded with `profile` and every command-zone card it names.
fn edit_loaded(profile: DeckProfile, cards: &[(Slot, Card)]) -> State {
    let (mut state, ticket) = edit_loading(profile.id);
    let effects = state.update(Action::Loaded {
        ticket,
        profile: Box::new(profile),
    });
    for effect in effects {
        let Effect::FetchCard { ticket, slot, .. } = effect else {
            panic!("only card fetches follow a load: {effect:?}");
        };
        let card = cards
            .iter()
            .find(|(s, _)| *s == slot)
            .map(|(_, c)| c.clone())
            .unwrap();
        let _ = state.update(Action::CardLoaded {
            ticket,
            card: Box::new(card),
        });
    }
    state
}

/// Types `text` into `slot` and returns the debounce's ticket.
fn type_search(state: &mut State, slot: Slot, text: &str) -> Ticket {
    let effects = state.update(Action::Type {
        slot,
        text: text.to_owned(),
    });
    let [Effect::Debounce { ticket, wait }] = effects.as_slice() else {
        panic!("a long enough query waits: {effects:?}");
    };
    assert_eq!(*wait, timing::COMMAND_ZONE_SEARCH_DEBOUNCE);
    *ticket
}

/// No tags.
const NONE: &[String] = &[];

fn toasts(effects: &[Effect]) -> Vec<Toast> {
    effects
        .iter()
        .filter_map(|e| {
            if let Effect::Toast(t) = e {
                Some(t.clone())
            } else {
                None
            }
        })
        .collect()
}

fn navigation(effects: &[Effect]) -> Vec<Destination> {
    effects
        .iter()
        .filter_map(|e| {
            if let Effect::Navigate(to) = e {
                Some(*to)
            } else {
                None
            }
        })
        .collect()
}

fn names(state: &State, slot: Slot) -> Option<String> {
    state
        .values()
        .slot(slot)
        .map(|c| c.scryfall_data.name.clone())
}

#[test]
fn create_opens_ready_and_offers_its_hint() {
    let mut state = State::new();
    let effects = state.update(Action::Load(Open::Create { seed: None }));
    assert!(matches!(
        effects.as_slice(),
        [Effect::OfferHint(OneTimeHint::CreateDeck)]
    ));
    assert_eq!(state.status(), Status::Ready);
    assert_eq!(state.mode().title(), "Create deck");
    assert_eq!(state.save_label(), Some("Save"));
    assert_eq!(state.name_error(), None, "an untouched name shows no error");
}

#[test]
fn a_seeded_partner_with_commander_comes_in_and_searches_its_partner() {
    let seed = partner_with("Pir, Imaginative Rascal", "Toothy, Imaginary Friend");
    let mut state = State::new();
    let effects = state.update(Action::Load(Open::Create {
        seed: Some(Box::new(seed)),
    }));
    assert!(
        matches!(
            effects.as_slice(),
            [Effect::OfferHint(_), Effect::FindPartner { mate, .. }] if mate == "Toothy, Imaginary Friend"
        ),
        "the hint, then the partner search: {effects:?}"
    );
    assert_eq!(state.values().format, Some(Format::Commander));
    assert_eq!(state.display(Slot::Commander), "Pir, Imaginative Rascal");
    assert_eq!(
        names(&state, Slot::Commander).as_deref(),
        Some("Pir, Imaginative Rascal")
    );
    assert!(state.shows(Slot::Partner));
}

#[test]
fn edit_loads_the_deck_then_its_command_zone() {
    let mut profile = deck_profile("Pirates");
    profile.format = Some(Format::Commander);
    profile.tags = vec!["ramp".to_owned()];
    let commander = card("Malcolm");
    let partner = card("Tymna");
    profile.commander_id = Some(commander.scryfall_data.id);
    profile.partner_commander_id = Some(partner.scryfall_data.id);
    let (mut state, ticket) = edit_loading(profile.id);
    assert_eq!(state.status(), Status::Loading);
    assert_eq!(state.save_label(), None);

    let effects = state.update(Action::Loaded {
        ticket,
        profile: Box::new(profile),
    });
    let fetched: Vec<(Slot, Uuid)> = effects
        .iter()
        .filter_map(|e| {
            if let Effect::FetchCard { slot, card_id, .. } = e {
                Some((*slot, *card_id))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        fetched,
        [
            (Slot::Commander, commander.scryfall_data.id),
            (Slot::Partner, partner.scryfall_data.id)
        ]
    );
    assert_eq!(
        state.status(),
        Status::Loading,
        "the form ghosts until its command zone is in"
    );
    assert_eq!(state.values().name, "Pirates");
    assert_eq!(state.save_label(), None, "nothing changed");

    // The partner lands before the commander, and the commander keeps it.
    let tickets: Vec<Ticket> = effects
        .iter()
        .filter_map(|e| {
            if let Effect::FetchCard { ticket, .. } = e {
                Some(*ticket)
            } else {
                None
            }
        })
        .collect();
    let _ = state.update(Action::CardLoaded {
        ticket: tickets[1],
        card: Box::new(partner),
    });
    assert_eq!(
        state.status(),
        Status::Loading,
        "the commander is still out"
    );
    let _ = state.update(Action::CardLoaded {
        ticket: tickets[0],
        card: Box::new(commander),
    });
    assert_eq!(state.status(), Status::Ready, "every card is in");
    assert_eq!(names(&state, Slot::Partner).as_deref(), Some("Tymna"));
    assert_eq!(state.display(Slot::Commander), "Malcolm");
    assert_eq!(state.display(Slot::Partner), "Tymna");
    assert!(!state.has_changes(), "loaded cards are saved cards");
}

#[test]
fn a_deck_with_no_command_zone_draws_as_it_loads() {
    let profile = deck_profile("Plain");
    let (mut state, ticket) = edit_loading(profile.id);
    let effects = state.update(Action::Loaded {
        ticket,
        profile: Box::new(profile),
    });
    assert!(effects.is_empty(), "no card to fetch: {effects:?}");
    assert_eq!(state.status(), Status::Ready);
}

#[test]
fn a_gone_deck_is_replaced_by_the_deck_list() {
    let (mut state, ticket) = edit_loading(Uuid::new_v4());
    assert!(matches!(
        state.update(Action::Gone { ticket }).as_slice(),
        [Effect::Replace(Destination::DeckList)]
    ));
    assert_eq!(state.status(), Status::Failed);
}

#[test]
fn a_failed_deck_load_shows_the_failure_line() {
    let (mut state, ticket) = edit_loading(Uuid::new_v4());
    assert!(state.update(Action::Failed { ticket }).is_empty());
    assert_eq!(state.status(), Status::Failed);
    assert!(
        state.update(Action::Save).is_empty(),
        "no save off a failed load"
    );
}

#[test]
fn retry_fetches_a_deck_that_failed_to_load_until_it_lands() {
    let profile = deck_profile("Back");
    let (mut state, first) = edit_loading(profile.id);
    assert!(
        state.update(Action::Retry).is_empty(),
        "the load is still out"
    );
    let _ = state.update(Action::Failed { ticket: first });
    let mut retry = || {
        let effects = state.update(Action::Retry);
        let [Effect::FetchDeck { ticket, deck_id }] = effects.as_slice() else {
            panic!("Retry only fetches the deck: {effects:?}");
        };
        assert_eq!(*deck_id, profile.id);
        assert_eq!(state.status(), Status::Loading, "the ghosts are back");
        *ticket
    };
    let second = retry();
    let _ = state.update(Action::Failed { ticket: second });
    assert_eq!(state.status(), Status::Failed, "refused again");
    let effects = state.update(Action::Retry);
    let [Effect::FetchDeck { ticket, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    let _ = state.update(Action::Loaded {
        ticket: *ticket,
        profile: Box::new(profile),
    });
    assert_eq!(state.status(), Status::Ready);
    assert_eq!(state.values().name, "Back");
    assert!(state.update(Action::Retry).is_empty(), "the deck is in");
}

#[test]
fn a_late_deck_reply_is_ignored() {
    let (mut state, ticket) = edit_loading(Uuid::new_v4());
    let _ = state.update(Action::Failed { ticket });
    let effects = state.update(Action::Loaded {
        ticket,
        profile: Box::new(deck_profile("Late")),
    });
    assert!(effects.is_empty());
    assert_eq!(state.status(), Status::Failed);
    assert_eq!(state.values().name, "");
}

#[test]
fn a_failed_card_load_leaves_the_slot_empty() {
    let mut profile = deck_profile("Deck");
    profile.format = Some(Format::Commander);
    profile.commander_id = Some(Uuid::new_v4());
    let (mut state, ticket) = edit_loading(profile.id);
    let effects = state.update(Action::Loaded {
        ticket,
        profile: Box::new(profile),
    });
    let [Effect::FetchCard { ticket, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    let ticket = *ticket;
    assert_eq!(state.status(), Status::Loading);
    assert!(state.update(Action::Failed { ticket }).is_empty());
    assert_eq!(state.status(), Status::Ready, "the form draws without it");
    let late = state.update(Action::CardLoaded {
        ticket,
        card: Box::new(card("Late")),
    });
    assert!(late.is_empty());
    assert_eq!(
        names(&state, Slot::Commander),
        None,
        "a late card is ignored"
    );
}

#[test]
fn the_name_error_shows_once_the_name_held_text() {
    let mut state = create();
    let _ = state.update(Action::SetName(String::new()));
    assert_eq!(state.name_error(), None, "never held text");
    let _ = state.update(Action::SetName("Burn".to_owned()));
    assert_eq!(state.name_error(), None);
    let _ = state.update(Action::SetName(String::new()));
    assert_eq!(state.name_error(), Some("Deck name is required"));
}

#[test]
fn the_name_error_holds_save_while_it_shows() {
    let mut state = create();
    assert!(!state.submit_held());
    let _ = state.update(Action::SetName("Burn".to_owned()));
    let _ = state.update(Action::SetName(String::new()));
    assert!(state.submit_held());
    let _ = state.update(Action::SetName("Burn".to_owned()));
    assert!(!state.submit_held());
}

#[test]
fn save_waits_for_a_name() {
    let mut state = create();
    assert!(!state.is_filled());
    assert!(
        state.update(Action::Save).is_empty(),
        "an empty form sends nothing"
    );
    assert_eq!(state.name_error(), None);
    let _ = state.update(Action::SetName("Burn".to_owned()));
    assert!(state.is_filled());
    let _ = state.update(Action::SetName(String::new()));
    assert!(!state.is_filled(), "a cleared name holds Save again");
    let _ = state.update(Action::SetName("   ".to_owned()));
    assert!(!state.is_filled(), "spaces alone are not a name");
    assert!(
        state.update(Action::Save).is_empty(),
        "spaces alone send nothing"
    );
    assert!(!state.is_saving());
}

#[test]
fn save_refuses_a_bad_name_inline() {
    let mut state = create();
    let _ = state.update(Action::SetName("x".repeat(65)));
    assert!(state.is_filled(), "a long name holds text");
    assert!(state.update(Action::Save).is_empty());
    assert_eq!(
        state.name_error(),
        Some("Deck names are 1 to 64 characters")
    );
    assert!(!state.is_saving());
}

#[test]
fn create_sends_the_form_and_opens_the_new_deck() {
    let mut state = create();
    let _ = state.update(Action::SetName("Burn".to_owned()));
    let effects = state.update(Action::Save);
    let [Effect::CreateDeck { ticket, request }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert_eq!(request.name, "Burn");
    assert!(state.is_saving());
    assert_eq!(state.save_label(), Some("Saving…"));
    assert!(state.update(Action::Save).is_empty(), "one save at a time");
    assert!(
        state.update(Action::Back).is_empty(),
        "Back is off while saving"
    );

    let deck_id = Uuid::new_v4();
    let effects = state.update(Action::Created {
        ticket: *ticket,
        deck_id,
    });
    assert!(
        matches!(
            effects.as_slice(),
            [Effect::Replace(Destination::Deck(id))] if *id == deck_id
        ),
        "the new deck takes the spent form's place, so Back skips it: {effects:?}"
    );
    assert!(toasts(&effects).is_empty(), "no success toast");
}

#[test]
fn a_failed_create_turns_save_back_on() {
    let mut state = create();
    let _ = state.update(Action::SetName("Burn".to_owned()));
    let effects = state.update(Action::Save);
    let [Effect::CreateDeck { ticket, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    let ticket = *ticket;
    assert!(state.update(Action::Failed { ticket }).is_empty());
    assert!(!state.is_saving());
    assert_eq!(state.save_label(), Some("Save"));
    let late = state.update(Action::Created {
        ticket,
        deck_id: Uuid::new_v4(),
    });
    assert!(late.is_empty(), "a late reply is ignored");
}

#[test]
fn a_taken_name_shows_on_the_name_field_and_holds_save_until_it_changes() {
    let mut state = create();
    let _ = state.update(Action::SetName("Burn".to_owned()));
    let effects = state.update(Action::Save);
    let [Effect::CreateDeck { ticket, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    let effects = state.update(Action::NameTaken { ticket: *ticket });
    assert!(
        toasts(&effects).is_empty(),
        "the field says it, not a toast"
    );
    assert!(!state.is_saving());
    assert_eq!(
        state.name_error(),
        Some("You already have a deck with that name")
    );
    assert!(
        state.submit_held(),
        "the same name would be turned down again"
    );

    let _ = state.update(Action::SetName("Burn 2".to_owned()));
    assert_eq!(state.name_error(), None);
    assert!(!state.submit_held());
}

#[test]
fn edit_s_taken_name_shows_on_the_name_field_too() {
    let mut state = edit_loaded(deck_profile("Burn"), &[]);
    let _ = state.update(Action::SetName("Sligh".to_owned()));
    let effects = state.update(Action::Save);
    let [Effect::UpdateDeck { ticket, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    let _ = state.update(Action::NameTaken { ticket: *ticket });
    assert!(!state.is_saving());
    assert_eq!(
        state.name_error(),
        Some("You already have a deck with that name")
    );
}

#[test]
fn a_taken_name_for_a_request_no_longer_waiting_changes_nothing() {
    let mut state = create();
    let _ = state.update(Action::SetName("Burn".to_owned()));
    let effects = state.update(Action::Save);
    let [Effect::CreateDeck { ticket, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    let ticket = *ticket;
    let _ = state.update(Action::Failed { ticket });
    let _ = state.update(Action::NameTaken { ticket });
    assert_eq!(state.name_error(), None);
}

#[test]
fn edit_sends_only_what_changed_and_returns_to_the_deck() {
    let profile = deck_profile("Burn");
    let deck_id = profile.id;
    let mut state = edit_loaded(profile, &[]);
    let _ = state.update(Action::SetName("Burn 2".to_owned()));
    assert_eq!(state.save_label(), Some("Save"));
    let effects = state.update(Action::Save);
    let [
        Effect::UpdateDeck {
            ticket,
            deck_id: id,
            request,
        },
    ] = effects.as_slice()
    else {
        panic!("{effects:?}");
    };
    assert_eq!(*id, deck_id);
    assert!(format!("{:?}", request.name).contains("Burn 2"));
    assert_eq!(request.format, Patch::Unchanged);
    let effects = state.update(Action::Updated { ticket: *ticket });
    assert!(!state.is_saving());
    assert_eq!(navigation(&effects), [Destination::Deck(deck_id)]);
    assert!(toasts(&effects).is_empty(), "no success toast");
}

#[test]
fn edit_with_nothing_changed_says_so() {
    let mut state = edit_loaded(deck_profile("Burn"), &[]);
    let effects = state.update(Action::Save);
    assert_eq!(
        toasts(&effects),
        [Toast::new(ToastKind::Error, "No changes to save", NORMAL)]
    );
    assert!(!state.is_saving());
}

#[test]
fn back_goes_where_each_mode_came_from() {
    let mut state = create();
    assert_eq!(
        navigation(&state.update(Action::Back)),
        [Destination::Previous]
    );
    let profile = deck_profile("Burn");
    let deck_id = profile.id;
    let mut state = edit_loaded(profile, &[]);
    assert_eq!(
        navigation(&state.update(Action::Back)),
        [Destination::Deck(deck_id)]
    );
}

#[test]
fn a_short_query_closes_the_results_and_a_long_one_searches_after_the_debounce() {
    let mut state = create();
    let _ = state.update(Action::TapFormat(Format::Commander));
    let effects = state.update(Action::Type {
        slot: Slot::Commander,
        text: "kr".to_owned(),
    });
    assert!(effects.is_empty());
    assert_eq!(state.results(Slot::Commander), None);
    assert_eq!(state.display(Slot::Commander), "kr");

    let ticket = type_search(&mut state, Slot::Commander, "kre");
    assert_eq!(state.results(Slot::Commander), Some(Results::Searching));
    let effects = state.update(Action::Debounced { ticket });
    let [
        Effect::SearchCards {
            ticket: sent,
            query,
        },
    ] = effects.as_slice()
    else {
        panic!("{effects:?}");
    };
    assert_eq!(*sent, ticket);
    assert_eq!(query.limit(), 5);

    let found = card("Krenko");
    let _ = state.update(Action::Searched {
        ticket,
        cards: vec![found.clone()],
    });
    assert_eq!(
        state.results(Slot::Commander),
        Some(Results::Found(vec![found]))
    );
}

#[test]
fn tymnas_partner_results_list_only_plain_partners() {
    let mut tymna = card("Tymna the Weaver");
    tymna.scryfall_data.keywords = Some(vec!["Partner".to_owned()]);
    let mut thrasios = card("Thrasios, Triton Hero");
    thrasios.scryfall_data.keywords = Some(vec!["Partner".to_owned()]);
    let mut pir = partner_with("Pir, Imaginative Rascal", "Toothy, Imaginary Friend");
    pir.scryfall_data.keywords = Some(vec!["Partner with".to_owned(), "Partner".to_owned()]);
    let mut state = create();
    let _ = state.update(Action::TapFormat(Format::Commander));
    let _ = state.update(Action::PickSwiped {
        slot: Slot::Commander,
        card: Box::new(tymna),
    });
    let ticket = type_search(&mut state, Slot::Partner, "a");
    let _ = state.update(Action::Debounced { ticket });
    let _ = state.update(Action::Searched {
        ticket,
        cards: vec![pir, thrasios.clone()],
    });
    assert_eq!(
        state.results(Slot::Partner),
        Some(Results::Found(vec![thrasios]))
    );
}

#[test]
fn partner_and_background_search_from_one_character() {
    let mut state = create();
    let _ = type_search(&mut state, Slot::Partner, "a");
    let _ = type_search(&mut state, Slot::Background, "b");
    let _ = type_search(&mut state, Slot::SignatureSpell, "abc");
}

#[test]
fn a_late_search_reply_is_ignored() {
    let mut state = create();
    let older = type_search(&mut state, Slot::Partner, "a");
    let newer = type_search(&mut state, Slot::Partner, "ab");
    assert!(state.update(Action::Debounced { ticket: older }).is_empty());
    let _ = state.update(Action::Searched {
        ticket: older,
        cards: vec![card("Old")],
    });
    assert_eq!(state.results(Slot::Partner), Some(Results::Searching));
    let _ = state.update(Action::Searched {
        ticket: newer,
        cards: Vec::new(),
    });
    assert_eq!(state.results(Slot::Partner), Some(Results::Empty));
}

#[test]
fn a_failed_search_closes_the_results() {
    let mut state = create();
    let ticket = type_search(&mut state, Slot::Background, "x");
    assert!(state.update(Action::Failed { ticket }).is_empty());
    assert_eq!(state.results(Slot::Background), None);
}

#[test]
fn the_filter_narrows_the_search_the_debounce_sends() {
    let mut state = create();
    let ticket = type_search(&mut state, Slot::Partner, "a");
    assert!(state.update(Action::ToggleFilter(Slot::Partner)).is_empty());
    assert!(!state.filter_on(Slot::Partner));
    let effects = state.update(Action::Debounced { ticket });
    let [Effect::SearchCards { query, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    let sent = serde_json::to_value(&**query).unwrap();
    assert!(
        sent.get("is_partner").is_none(),
        "the Filter was off when it fired: {sent}"
    );
}

#[test]
fn typing_over_a_card_lets_it_go_and_tapping_the_input_clears_it() {
    let mut state = create();
    let _ = state.update(Action::TapFormat(Format::Commander));
    let pick = |state: &mut State| {
        let _ = state.update(Action::PickSwiped {
            slot: Slot::Commander,
            card: Box::new(card("Krenko")),
        });
    };
    pick(&mut state);
    let _ = state.update(Action::Type {
        slot: Slot::Commander,
        text: "z".to_owned(),
    });
    assert_eq!(
        names(&state, Slot::Commander),
        None,
        "Save sends no hidden card"
    );
    assert_eq!(state.display(Slot::Commander), "z");
    pick(&mut state);
    let _ = state.update(Action::TapInput(Slot::Commander));
    assert_eq!(names(&state, Slot::Commander), None);
    assert_eq!(state.display(Slot::Commander), "");
    assert!(!state.has_query(Slot::Commander));
}

#[test]
fn the_input_clear_keeps_the_card_and_the_label_clear_drops_it() {
    let mut state = create();
    let _ = type_search(&mut state, Slot::Partner, "ty");
    let _ = state.update(Action::PickSwiped {
        slot: Slot::Partner,
        card: Box::new(card("Tymna")),
    });
    let _ = state.update(Action::ClearSearch(Slot::Partner));
    assert_eq!(names(&state, Slot::Partner).as_deref(), Some("Tymna"));
    assert_eq!(state.display(Slot::Partner), "");
    assert_eq!(state.results(Slot::Partner), None);
    let _ = state.update(Action::ClearSlot(Slot::Partner));
    assert_eq!(names(&state, Slot::Partner), None);
}

#[test]
fn the_x_lets_a_typed_and_picked_card_go_so_save_never_sends_it() {
    let mut state = create();
    let _ = state.update(Action::TapFormat(Format::Commander));
    for (slot, name) in [(Slot::Commander, "Narset"), (Slot::Partner, "Tymna")] {
        let ticket = type_search(&mut state, slot, name);
        let _ = state.update(Action::Searched {
            ticket,
            cards: vec![card(name)],
        });
        let _ = state.update(Action::PickResult {
            slot,
            card: Box::new(card(name)),
        });
        assert_eq!(state.display(slot), name);

        let clear = state.clearing(slot);
        let _ = state.update(clear);

        assert_eq!(names(&state, slot), None, "{slot:?} still holds the card");
        assert_eq!(state.display(slot), "");
        assert!(!state.has_query(slot));
    }
}

#[test]
fn the_x_with_no_card_picked_clears_the_typed_text() {
    let mut state = create();
    let _ = type_search(&mut state, Slot::Background, "ag");
    let clear = state.clearing(Slot::Background);
    let _ = state.update(clear);
    assert!(!state.has_query(Slot::Background));
    assert_eq!(state.display(Slot::Background), "");
}

#[test]
fn a_result_pick_closes_the_results_and_a_swipe_pick_leaves_them() {
    let mut state = create();
    let ticket = type_search(&mut state, Slot::Background, "a");
    let _ = state.update(Action::Searched {
        ticket,
        cards: vec![card("Agent")],
    });
    let _ = state.update(Action::PickSwiped {
        slot: Slot::Background,
        card: Box::new(card("Swiped")),
    });
    assert!(state.results(Slot::Background).is_some());
    assert_eq!(state.display(Slot::Background), "Swiped");
    let _ = state.update(Action::PickResult {
        slot: Slot::Background,
        card: Box::new(card("Agent")),
    });
    assert_eq!(state.results(Slot::Background), None);
    assert_eq!(state.display(Slot::Background), "Agent");
    assert!(state.has_query(Slot::Background), "the typed text stays");
}

#[test]
fn a_new_commander_clears_the_partner_and_background() {
    let mut state = create();
    let _ = state.update(Action::TapFormat(Format::Commander));
    let _ = state.update(Action::PickSwiped {
        slot: Slot::Commander,
        card: Box::new(card("First")),
    });
    let _ = state.update(Action::PickSwiped {
        slot: Slot::Partner,
        card: Box::new(card("Mate")),
    });
    let _ = type_search(&mut state, Slot::Background, "bg");
    let _ = state.update(Action::PickResult {
        slot: Slot::Commander,
        card: Box::new(card("Second")),
    });
    assert_eq!(names(&state, Slot::Partner), None);
    assert_eq!(state.display(Slot::Partner), "");
    assert!(!state.has_query(Slot::Background));
    assert_eq!(state.results(Slot::Background), None);
}

#[test]
fn a_partner_with_commander_fills_its_partner_and_says_so() {
    let mut state = create();
    let _ = state.update(Action::TapFormat(Format::Commander));
    let pir = partner_with("Pir, Imaginative Rascal", "Toothy, Imaginary Friend");
    let picked = pir.scryfall_data.id;
    let effects = state.update(Action::PickResult {
        slot: Slot::Commander,
        card: Box::new(pir),
    });
    let [Effect::FindPartner { mate, query, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert_eq!(mate, "Toothy, Imaginary Friend");
    assert_eq!(query.limit(), 5);
    let effects = state.update(Action::PartnerSearched {
        picked,
        mate: mate.clone(),
        cards: vec![card("Toothy, Imaginary Friend")],
    });
    assert_eq!(
        toasts(&effects),
        [Toast::new(
            ToastKind::Info,
            "Partner found and selected: Toothy, Imaginary Friend",
            NORMAL
        )]
    );
    assert_eq!(state.display(Slot::Partner), "Toothy, Imaginary Friend");
}

#[test]
fn a_partner_reply_for_an_older_commander_is_ignored() {
    let mut state = create();
    let _ = state.update(Action::TapFormat(Format::Commander));
    let pir = partner_with("Pir, Imaginative Rascal", "Toothy, Imaginary Friend");
    let picked = pir.scryfall_data.id;
    let _ = state.update(Action::PickSwiped {
        slot: Slot::Commander,
        card: Box::new(pir),
    });
    let _ = state.update(Action::PickSwiped {
        slot: Slot::Commander,
        card: Box::new(card("Other")),
    });
    let effects = state.update(Action::PartnerSearched {
        picked,
        mate: "Toothy, Imaginary Friend".to_owned(),
        cards: vec![card("Toothy, Imaginary Friend")],
    });
    assert!(effects.is_empty());
    assert_eq!(names(&state, Slot::Partner), None);
}

#[test]
fn a_format_change_clears_the_command_zone_and_turns_every_filter_on() {
    let mut state = create();
    let _ = state.update(Action::TapFormat(Format::Oathbreaker));
    let _ = state.update(Action::PickSwiped {
        slot: Slot::Commander,
        card: Box::new(card("Walker")),
    });
    let _ = state.update(Action::PickSwiped {
        slot: Slot::SignatureSpell,
        card: Box::new(card("Spell")),
    });
    let _ = state.update(Action::ToggleFilter(Slot::SignatureSpell));
    assert_eq!(state.label(Slot::Commander), "Oathbreaker");

    let _ = state.update(Action::TapFormat(Format::Oathbreaker));
    assert_eq!(
        state.values().format,
        None,
        "tapping the picked format clears it"
    );
    assert_eq!(names(&state, Slot::Commander), None);
    assert_eq!(names(&state, Slot::SignatureSpell), None);
    assert_eq!(state.display(Slot::SignatureSpell), "");
    assert!(state.filter_on(Slot::SignatureSpell));
    assert!(!state.shows(Slot::Commander));

    let _ = state.update(Action::TapFormat(Format::Commander));
    let _ = state.update(Action::ClearFormat);
    assert_eq!(state.values().format, None);
}

#[test]
fn a_format_picked_back_within_the_form_brings_its_command_zone_back() {
    let mut state = create();
    let _ = state.update(Action::TapFormat(Format::Commander));
    let _ = state.update(Action::PickSwiped {
        slot: Slot::Commander,
        card: Box::new(card("Krenko")),
    });
    let _ = state.update(Action::TapFormat(Format::Oathbreaker));
    assert_eq!(
        names(&state, Slot::Commander),
        None,
        "Oathbreaker clears it"
    );
    let _ = state.update(Action::PickSwiped {
        slot: Slot::Commander,
        card: Box::new(card("Walker")),
    });
    let _ = state.update(Action::PickSwiped {
        slot: Slot::SignatureSpell,
        card: Box::new(card("Spell")),
    });

    let _ = state.update(Action::TapFormat(Format::Commander));
    assert_eq!(
        names(&state, Slot::Commander).as_deref(),
        Some("Krenko"),
        "Commander's own commander comes back"
    );
    assert_eq!(state.display(Slot::Commander), "Krenko");
    assert_eq!(names(&state, Slot::SignatureSpell), None);

    let _ = state.update(Action::TapFormat(Format::Oathbreaker));
    assert_eq!(names(&state, Slot::Commander).as_deref(), Some("Walker"));
    assert_eq!(
        names(&state, Slot::SignatureSpell).as_deref(),
        Some("Spell")
    );

    let _ = state.update(Action::ClearFormat);
    assert_eq!(names(&state, Slot::Commander), None);
    let _ = state.update(Action::TapFormat(Format::Oathbreaker));
    assert_eq!(
        names(&state, Slot::Commander).as_deref(),
        Some("Walker"),
        "a cleared format picked again brings its zone back"
    );
}

#[test]
fn a_new_form_brings_back_nothing_from_another() {
    let mut first = create();
    let _ = first.update(Action::TapFormat(Format::Commander));
    let _ = first.update(Action::PickSwiped {
        slot: Slot::Commander,
        card: Box::new(card("Krenko")),
    });
    let _ = first.update(Action::TapFormat(Format::Oathbreaker));
    let mut second = create();
    let _ = second.update(Action::TapFormat(Format::Oathbreaker));
    let _ = second.update(Action::TapFormat(Format::Commander));
    assert_eq!(names(&second, Slot::Commander), None);
}

#[test]
fn the_format_picker_puts_the_command_zone_back_on_back() {
    let mut state = create();
    let _ = state.update(Action::TapFormat(Format::Commander));
    let _ = state.update(Action::PickSwiped {
        slot: Slot::Commander,
        card: Box::new(card("Krenko")),
    });
    let _ = state.update(Action::OpenPicker(Picker::Format));
    assert_eq!(state.picker(), Some(Picker::Format));
    assert!(state.picker_unchanged());
    let _ = state.update(Action::TapFormat(Format::Brawl));
    assert!(!state.picker_unchanged());
    assert_eq!(names(&state, Slot::Commander), None);

    assert!(state.update(Action::BackPicker).is_empty());
    assert!(state.is_asking_discard());
    assert_eq!(
        state.picker(),
        Some(Picker::Format),
        "it asks before closing"
    );
    assert_eq!(state.values().format, Some(Format::Brawl));

    assert!(state.update(Action::DiscardPicker).is_empty());
    assert!(!state.is_asking_discard());
    assert_eq!(state.picker(), None);
    assert_eq!(state.values().format, Some(Format::Commander));
    assert_eq!(names(&state, Slot::Commander).as_deref(), Some("Krenko"));
    assert_eq!(state.display(Slot::Commander), "Krenko");
}

#[test]
fn format_back_with_the_same_format_still_restores_quietly() {
    let mut state = create();
    let _ = state.update(Action::TapFormat(Format::Commander));
    let _ = state.update(Action::PickSwiped {
        slot: Slot::Commander,
        card: Box::new(card("Krenko")),
    });
    let _ = state.update(Action::OpenPicker(Picker::Format));
    let _ = state.update(Action::TapFormat(Format::Commander));
    let _ = state.update(Action::TapFormat(Format::Commander));
    assert!(state.picker_unchanged());
    assert!(state.update(Action::BackPicker).is_empty());
    assert!(!state.is_asking_discard(), "nothing to ask about");
    assert_eq!(state.picker(), None);
    assert_eq!(names(&state, Slot::Commander).as_deref(), Some("Krenko"));
}

#[test]
fn format_save_keeps_the_pick() {
    let mut state = create();
    let _ = state.update(Action::OpenPicker(Picker::Format));
    let _ = state.update(Action::TapFormat(Format::Modern));
    assert!(state.update(Action::SavePicker).is_empty());
    assert_eq!(state.picker(), None);
    assert_eq!(state.values().format, Some(Format::Modern));
}

fn catalog() -> Vec<DeckTagView> {
    vec![DeckTagView {
        slug: "ramp".to_owned(),
        display_name: "Ramp".to_owned(),
        description: String::new(),
        seed_otags: vec!["mana-rock".to_owned()],
    }]
}

#[test]
fn saving_deck_tags_seeds_oracle_tags_and_says_so() {
    let mut state = create();
    let _ = state.update(Action::Catalog(catalog()));
    let _ = state.update(Action::OpenPicker(Picker::DeckTags));
    let _ = state.update(Action::ToggleTag {
        picker: TagPicker::DeckTags,
        slug: "ramp".to_owned(),
    });
    let effects = state.update(Action::SavePicker);
    assert_eq!(
        toasts(&effects),
        [Toast::new(
            ToastKind::Info,
            "Oracle tags derived from your deck tags",
            NORMAL
        )]
    );
    assert_eq!(state.tags(TagPicker::OracleTags), ["mana-rock"]);

    // Taking the deck tag off and closing again drops its seed.
    let _ = state.update(Action::OpenPicker(Picker::DeckTags));
    let _ = state.update(Action::ClearTags(TagPicker::DeckTags));
    assert!(state.update(Action::SavePicker).is_empty());
    assert_eq!(state.tags(TagPicker::OracleTags), NONE);
}

#[test]
fn deck_tag_back_asks_then_discard_reverts_and_reseeds() {
    let mut state = create();
    let _ = state.update(Action::Catalog(catalog()));
    let _ = state.update(Action::OpenPicker(Picker::DeckTags));
    let _ = state.update(Action::ToggleTag {
        picker: TagPicker::DeckTags,
        slug: "ramp".to_owned(),
    });
    assert!(state.update(Action::BackPicker).is_empty());
    assert!(state.is_asking_discard());
    assert_eq!(
        state.tags(TagPicker::DeckTags),
        ["ramp"],
        "the picks stay while it asks"
    );
    assert_eq!(
        toasts(&state.update(Action::DiscardPicker)),
        Vec::<Toast>::new()
    );
    assert_eq!(state.picker(), None);
    assert_eq!(state.tags(TagPicker::DeckTags), NONE);
    assert_eq!(state.tags(TagPicker::OracleTags), NONE);
}

#[test]
fn clearing_deck_tags_on_the_form_does_not_reseed() {
    let mut state = create();
    let _ = state.update(Action::Catalog(catalog()));
    let _ = state.update(Action::OpenPicker(Picker::DeckTags));
    let _ = state.update(Action::ToggleTag {
        picker: TagPicker::DeckTags,
        slug: "ramp".to_owned(),
    });
    let _ = state.update(Action::SavePicker);
    let _ = state.update(Action::RemoveTag {
        picker: TagPicker::DeckTags,
        slug: "ramp".to_owned(),
    });
    assert_eq!(state.tags(TagPicker::DeckTags), NONE);
    assert_eq!(state.tags(TagPicker::OracleTags), ["mana-rock"]);
}

#[test]
fn edit_reseeds_from_the_saved_tags() {
    let mut profile = deck_profile("Ramp");
    profile.tags = vec!["ramp".to_owned()];
    profile.oracle_tags = zwipe_core::domain::deck::seed_oracle_tags(&profile.tags);
    profile.oracle_tags.push("manual".to_owned());
    let mut state = edit_loaded(profile, &[]);
    let _ = state.update(Action::OpenPicker(Picker::DeckTags));
    let _ = state.update(Action::ClearTags(TagPicker::DeckTags));
    let _ = state.update(Action::SavePicker);
    assert_eq!(
        state.tags(TagPicker::OracleTags),
        ["manual"],
        "the saved seed goes, the manual pick stays"
    );
}

#[test]
fn a_tag_tap_past_the_cap_warns() {
    let mut state = create();
    let _ = state.update(Action::OpenPicker(Picker::DeckTags));
    for i in 0..MAX_DECK_TAGS {
        let effects = state.update(Action::ToggleTag {
            picker: TagPicker::DeckTags,
            slug: format!("t{i}"),
        });
        assert!(effects.is_empty());
    }
    let effects = state.update(Action::ToggleTag {
        picker: TagPicker::DeckTags,
        slug: "more".to_owned(),
    });
    assert_eq!(toasts(&effects), [TagPicker::DeckTags.cap_toast()]);
    assert_eq!(state.tags(TagPicker::DeckTags).len(), MAX_DECK_TAGS);
}

#[test]
fn the_oracle_tag_picker_reverts_on_back_and_adopts_from_the_dictionary() {
    let mut state = create();
    let _ = state.update(Action::OpenPicker(Picker::OracleTags));
    assert_eq!(state.picker(), Some(Picker::OracleTags));
    let effects = state.update(Action::AdoptOracleTag("ramp".to_owned()));
    assert_eq!(
        toasts(&effects),
        [Toast::new(ToastKind::Success, "Tag added to deck", QUICK)]
    );
    let effects = state.update(Action::AdoptOracleTag("ramp".to_owned()));
    assert_eq!(
        toasts(&effects),
        [Toast::new(ToastKind::Info, "Tag already added", QUICK)]
    );
    assert!(!state.picker_unchanged());
    let _ = state.update(Action::BackPicker);
    assert!(state.is_asking_discard());
    let _ = state.update(Action::DiscardPicker);
    assert_eq!(state.tags(TagPicker::OracleTags), NONE);
}

#[test]
fn keep_leaves_the_picker_open_with_its_picks() {
    let mut state = create();
    let _ = state.update(Action::OpenPicker(Picker::OracleTags));
    let _ = state.update(Action::ToggleTag {
        picker: TagPicker::OracleTags,
        slug: "ramp".to_owned(),
    });
    let _ = state.update(Action::BackPicker);
    assert!(state.update(Action::KeepPicker).is_empty());
    assert!(!state.is_asking_discard());
    assert_eq!(state.picker(), Some(Picker::OracleTags));
    assert_eq!(state.tags(TagPicker::OracleTags), ["ramp"]);
    assert!(!state.picker_unchanged(), "Save still keeps them");

    let _ = state.update(Action::ToggleTag {
        picker: TagPicker::OracleTags,
        slug: "ramp".to_owned(),
    });
    let _ = state.update(Action::BackPicker);
    assert!(
        !state.is_asking_discard(),
        "tapped back to what it opened on"
    );
    assert_eq!(state.picker(), None);
}

#[test]
fn the_plain_fields_follow_their_chips_and_buttons() {
    let mut state = create();
    let _ = state.update(Action::TogglePowerLevel(PowerLevel::Core));
    assert_eq!(state.values().power_level, Some(PowerLevel::Core));
    let _ = state.update(Action::TogglePowerLevel(PowerLevel::Core));
    assert_eq!(state.values().power_level, None, "tapping it again unpicks");
    let _ = state.update(Action::TogglePowerLevel(PowerLevel::Core));
    let _ = state.update(Action::ClearPowerLevel);
    assert_eq!(state.values().power_level, None);

    let _ = state.update(Action::TapFormat(Format::Commander));
    let _ = state.update(Action::StepTarget(CardTarget::Lands, Step::Up));
    assert_eq!(
        state.values().land_target,
        Some(38),
        "+ steps from 37 (default)"
    );
    let _ = state.update(Action::StepTarget(CardTarget::Lands, Step::Down));
    assert_eq!(state.values().land_target, Some(37));
    let _ = state.update(Action::ClearTarget(CardTarget::Lands));
    assert_eq!(state.values().land_target, None);

    let _ = state.update(Action::TypePrice("$12.5a".to_owned()));
    assert_eq!(state.values().price_text, "12.5");
    let _ = state.update(Action::ClearPrice);
    assert_eq!(state.values().price_text, "");
    let _ = state.update(Action::PickCurrency(PriceCurrency::Eur));
    assert_eq!(state.values().currency, PriceCurrency::Eur);

    let _ = state.update(Action::ToggleOtherTag(DeckOtherTag::Budget));
    assert_eq!(state.values().other_tags, [DeckOtherTag::Budget]);
    let _ = state.update(Action::ToggleOtherTag(DeckOtherTag::Budget));
    assert_eq!(state.values().other_tags, []);
    let _ = state.update(Action::ToggleOtherTag(DeckOtherTag::Budget));
    let _ = state.update(Action::ClearOtherTags);
    assert_eq!(state.values().other_tags, []);
}

#[test]
fn a_fresh_create_has_nothing_to_lose_until_a_field_changes() {
    let mut state = create();
    assert!(!state.has_unsaved_changes(), "an empty form loses nothing");
    let _ = state.update(Action::SetName("Burn".to_owned()));
    assert!(state.has_unsaved_changes());
    let _ = state.update(Action::SetName(String::new()));
    assert!(
        !state.has_unsaved_changes(),
        "back to empty is back to nothing"
    );
    let _ = state.update(Action::StepTarget(CardTarget::Lands, Step::Up));
    assert!(state.has_unsaved_changes(), "a budget field counts");
}

#[test]
fn a_seeded_create_measures_from_its_seed() {
    let mut state = State::new();
    let _ = state.update(Action::Load(Open::Create {
        seed: Some(Box::new(card("Krenko"))),
    }));
    assert!(
        !state.has_unsaved_changes(),
        "the handed-over commander is where the form starts"
    );
    let _ = state.update(Action::ClearSlot(Slot::Commander));
    assert!(state.has_unsaved_changes());
}

#[test]
fn a_swipe_select_pick_is_a_change() {
    let mut state = create();
    let _ = state.update(Action::TapFormat(Format::Commander));
    let _ = state.update(Action::PickSwiped {
        slot: Slot::Commander,
        card: Box::new(card("Krenko")),
    });
    assert!(state.has_unsaved_changes());
}

#[test]
fn an_open_pickers_unkept_pick_is_a_change_until_back_puts_it_back() {
    let mut state = create();
    let _ = state.update(Action::OpenPicker(Picker::Format));
    assert!(
        !state.has_unsaved_changes(),
        "opening a picker changes nothing"
    );
    let _ = state.update(Action::TapFormat(Format::Modern));
    assert!(state.has_unsaved_changes());
    let _ = state.update(Action::BackPicker);
    assert!(state.has_unsaved_changes(), "still asking");
    let _ = state.update(Action::DiscardPicker);
    assert!(!state.has_unsaved_changes());
}

#[test]
fn edit_has_nothing_to_lose_while_loading_or_failed_or_unchanged() {
    let profile = deck_profile("Burn");
    let (mut loading, ticket) = edit_loading(profile.id);
    assert!(
        !loading.has_unsaved_changes(),
        "nothing to lose while loading"
    );
    let _ = loading.update(Action::Failed { ticket });
    assert!(!loading.has_unsaved_changes(), "nor once the load failed");

    let mut state = edit_loaded(profile, &[]);
    assert!(!state.has_unsaved_changes());
    let _ = state.update(Action::SetName("Burn 2".to_owned()));
    assert!(state.has_unsaved_changes());
    let _ = state.update(Action::SetName("Burn".to_owned()));
    assert!(
        !state.has_unsaved_changes(),
        "the saved name back is no change"
    );
}

#[test]
fn a_save_that_went_through_leaves_nothing_to_lose() {
    let mut state = create();
    let _ = state.update(Action::SetName("Burn".to_owned()));
    let effects = state.update(Action::Save);
    let [Effect::CreateDeck { ticket, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    let ticket = *ticket;
    assert!(
        state.has_unsaved_changes(),
        "still unsaved while the save is out"
    );
    let _ = state.update(Action::Created {
        ticket,
        deck_id: Uuid::new_v4(),
    });
    assert!(!state.has_unsaved_changes());

    let mut state = edit_loaded(deck_profile("Burn"), &[]);
    let _ = state.update(Action::SetName("Burn 2".to_owned()));
    let effects = state.update(Action::Save);
    let [Effect::UpdateDeck { ticket, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    let _ = state.update(Action::Updated { ticket: *ticket });
    assert!(!state.has_unsaved_changes());
}

#[test]
fn a_failed_save_keeps_the_changes_unsaved() {
    let mut state = create();
    let _ = state.update(Action::SetName("Burn".to_owned()));
    let effects = state.update(Action::Save);
    let [Effect::CreateDeck { ticket, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    let _ = state.update(Action::Failed { ticket: *ticket });
    assert!(state.has_unsaved_changes());
}

#[test]
fn a_format_switch_moves_an_untouched_land_target_and_discard_puts_it_back() {
    let mut state = create();
    let _ = state.update(Action::OpenPicker(Picker::Format));
    let _ = state.update(Action::TapFormat(Format::Commander));
    let _ = state.update(Action::SavePicker);
    let _ = state.update(Action::StepTarget(CardTarget::Lands, Step::Up));
    let _ = state.update(Action::StepTarget(CardTarget::Lands, Step::Down));
    assert_eq!(
        state.values().land_target,
        Some(37),
        "back on Commander's usual count"
    );

    let _ = state.update(Action::OpenPicker(Picker::Format));
    let _ = state.update(Action::TapFormat(Format::Oathbreaker));
    assert_eq!(
        state.values().land_target,
        Some(24),
        "it follows to Oathbreaker's"
    );
    let _ = state.update(Action::DiscardPicker);
    assert_eq!(state.values().land_target, Some(37), "Discard puts it back");

    let _ = state.update(Action::StepTarget(CardTarget::Lands, Step::Up));
    let _ = state.update(Action::OpenPicker(Picker::Format));
    let _ = state.update(Action::TapFormat(Format::Oathbreaker));
    assert_eq!(
        state.values().land_target,
        Some(38),
        "a target the user set stays"
    );
}

#[test]
fn a_long_name_says_the_limit_in_plain_words() {
    let mut state = create();
    let _ = state.update(Action::SetName("x".repeat(65)));
    assert_eq!(
        state.name_error(),
        Some("Deck names are 1 to 64 characters")
    );
}

/// A saved Commander deck led by a partner pair, with a Background chosen too.
fn edit_partnered() -> State {
    let mut profile = deck_profile("Partners");
    profile.format = Some(Format::Commander);
    let mut commander = card("Tymna the Weaver");
    commander.scryfall_data.keywords = Some(vec!["Partner".to_owned()]);
    let mut partner = card("Thrasios, Triton Hero");
    partner.scryfall_data.keywords = Some(vec!["Partner".to_owned()]);
    let background = card("Raised by Giants");
    profile.commander_id = Some(commander.scryfall_data.id);
    profile.partner_commander_id = Some(partner.scryfall_data.id);
    profile.background_id = Some(background.scryfall_data.id);
    edit_loaded(
        profile,
        &[
            (Slot::Commander, commander),
            (Slot::Partner, partner),
            (Slot::Background, background),
        ],
    )
}

#[test]
fn discarding_a_format_pick_leaves_edit_unchanged() {
    let mut state = edit_partnered();
    assert!(!state.has_unsaved_changes(), "a fresh Edit loses nothing");
    let before = state.values().clone();
    let _ = state.update(Action::OpenPicker(Picker::Format));
    let _ = state.update(Action::TapFormat(Format::Pauper));
    let _ = state.update(Action::BackPicker);
    let _ = state.update(Action::DiscardPicker);
    assert_eq!(state.values(), &before, "Discard puts the whole form back");
    assert!(!state.has_unsaved_changes());
    assert_eq!(state.save_label(), None, "nothing to save");
}

#[test]
fn discarding_a_deck_tag_change_leaves_edit_unchanged() {
    let mut profile = deck_profile("Ramp");
    profile.tags = vec!["ramp".to_owned()];
    profile.oracle_tags = Vec::new();
    let mut state = edit_loaded(profile, &[]);
    let _ = state.update(Action::Catalog(catalog()));
    assert!(!state.has_unsaved_changes());
    let before = state.values().clone();
    let _ = state.update(Action::OpenPicker(Picker::DeckTags));
    let _ = state.update(Action::ToggleTag {
        picker: TagPicker::DeckTags,
        slug: "ramp".to_owned(),
    });
    let _ = state.update(Action::BackPicker);
    let _ = state.update(Action::DiscardPicker);
    assert_eq!(state.values(), &before, "the oracle tags are as saved too");
    assert!(!state.has_unsaved_changes());
}

#[test]
fn discarding_an_oracle_tag_change_leaves_edit_unchanged() {
    let mut profile = deck_profile("Rocks");
    profile.oracle_tags = vec!["mana-rock".to_owned()];
    let mut state = edit_loaded(profile, &[]);
    let before = state.values().clone();
    let _ = state.update(Action::OpenPicker(Picker::OracleTags));
    let _ = state.update(Action::ToggleTag {
        picker: TagPicker::OracleTags,
        slug: "mana-rock".to_owned(),
    });
    let _ = state.update(Action::BackPicker);
    let _ = state.update(Action::DiscardPicker);
    assert_eq!(state.values(), &before);
    assert!(!state.has_unsaved_changes());
}

/// The id `effects`' one create sends.
fn create_id(effects: &[Effect]) -> (Ticket, Option<Uuid>) {
    let [Effect::CreateDeck { ticket, request }] = effects else {
        panic!("{effects:?}");
    };
    (*ticket, request.id)
}

#[test]
fn a_save_after_a_failed_one_sends_the_same_deck_id_until_the_form_changes() {
    let mut state = create();
    let _ = state.update(Action::SetName("Burn".to_owned()));
    let (ticket, first) = create_id(&state.update(Action::Save));
    assert!(first.is_some(), "a create carries a deck id");
    let _ = state.update(Action::Failed { ticket });

    // The first may have landed: the same form goes again under the same id, and the server
    // answers the deck it made.
    let (ticket, again) = create_id(&state.update(Action::Save));
    assert_eq!(again, first, "the same form, the same id");
    let _ = state.update(Action::Failed { ticket });

    let _ = state.update(Action::SetName("Burn 2".to_owned()));
    let (ticket, changed) = create_id(&state.update(Action::Save));
    assert!(changed.is_some());
    assert_ne!(changed, first, "a changed form is a new deck");
    let _ = state.update(Action::Failed { ticket });
    let _ = state.update(Action::SetName("Burn".to_owned()));
    let (_, back) = create_id(&state.update(Action::Save));
    assert_ne!(
        back, first,
        "the id follows the last form sent, not every form ever sent"
    );
}

/// An unset land target shows the count the warnings use, the format's default.
#[test]
fn an_unset_land_target_shows_the_format_s_default() {
    let row = |own, format| CardTargetRow::new(CardTarget::Lands, own, format);
    assert_eq!(row(None, Some(Format::Commander)).value, "37");
    assert_eq!(row(None, Some(Format::Standard)).value, "24");
    assert_eq!(row(None, None).value, NOT_SET, "no format, no count");
    assert!(row(None, None).is_placeholder);
    assert!(!row(None, Some(Format::Commander)).is_placeholder);
    assert!(!row(Some(36), None).is_placeholder);
    assert_eq!(
        row(Some(36), Some(Format::Commander)).value,
        "36",
        "the user's own"
    );
    assert_eq!(
        row(Some(37), Some(Format::Commander)).value,
        "37",
        "set to the default is still set"
    );
}

#[test]
fn a_short_query_is_measured_in_letters_not_bytes() {
    let mut state = create();
    let _ = state.update(Action::TapFormat(Format::Commander));
    let effects = state.update(Action::Type {
        slot: Slot::Commander,
        text: "éa".to_owned(),
    });
    assert!(effects.is_empty(), "two letters, three bytes: {effects:?}");
    assert_eq!(state.results(Slot::Commander), None);
}

const RAMP: CardTarget = CardTarget::Role(TargetRole::Ramp);

/// What the card targets field shows.
fn target_summaries(state: &State) -> Vec<String> {
    state
        .card_targets()
        .into_iter()
        .filter_map(|row| row.summary)
        .collect()
}

#[test]
fn the_card_target_rows_show_the_users_number_then_the_default() {
    let mut state = create();
    assert!(
        state
            .card_targets()
            .iter()
            .all(|row| row.value == NOT_SET && row.is_placeholder && !row.is_set),
        "no format, no counts"
    );
    assert_eq!(target_summaries(&state), Vec::<String>::new());

    let _ = state.update(Action::TapFormat(Format::Commander));
    assert_eq!(
        target_summaries(&state),
        ["Lands 37", "Ramp 10", "Draw 10", "Removal 8", "Wipes 3"]
    );
    let _ = state.update(Action::StepTarget(RAMP, Step::Up));
    let _ = state.update(Action::StepTarget(RAMP, Step::Down));
    let rows = state.card_targets();
    assert_eq!(rows[0].value, "37", "a default reads as its number alone");
    assert!(!rows[0].is_set && !rows[0].is_placeholder);
    assert_eq!(rows[1].name, "Ramp");
    assert_eq!(rows[1].value, "10", "set to the default is still set");
    assert!(rows[1].is_set);

    let _ = state.update(Action::ClearTarget(RAMP));
    assert_eq!(state.card_targets()[1].value, "10");

    let _ = state.update(Action::TapFormat(Format::Modern));
    assert_eq!(
        target_summaries(&state),
        ["Lands 24"],
        "a 60-card format has only a usual land count"
    );
    assert_eq!(state.card_targets()[1].value, NOT_SET);
    let _ = state.update(Action::StepTarget(RAMP, Step::Up));
    assert_eq!(
        target_summaries(&state),
        ["Lands 24", "Ramp 0"],
        "0 is a number"
    );
}

#[test]
fn the_card_targets_drawer_keeps_on_save_and_puts_back_on_discard() {
    let mut state = create();
    let _ = state.update(Action::TapFormat(Format::Commander));
    let _ = state.update(Action::OpenCardTargets);
    assert_eq!(state.picker(), Some(Picker::CardTargets));
    assert!(state.picker_unchanged());

    for target in CardTarget::ALL {
        let _ = state.update(Action::StepTarget(target, Step::Up));
    }
    assert!(!state.picker_unchanged());
    let _ = state.update(Action::BackPicker);
    assert!(state.is_asking_discard(), "Back asks before losing a step");
    let _ = state.update(Action::KeepPicker);
    assert_eq!(state.picker(), Some(Picker::CardTargets));
    let _ = state.update(Action::BackPicker);
    let _ = state.update(Action::DiscardPicker);
    assert_eq!(state.picker(), None);
    assert_eq!(
        state.values().target_counts(),
        [None; 5],
        "Discard puts back all five"
    );

    let _ = state.update(Action::OpenPicker(Picker::CardTargets));
    let _ = state.update(Action::StepTarget(RAMP, Step::Up));
    let _ = state.update(Action::SavePicker);
    assert_eq!(state.picker(), None);
    assert_eq!(state.values().ramp_target, Some(11));

    let _ = state.update(Action::OpenCardTargets);
    let _ = state.update(Action::BackPicker);
    assert_eq!(
        state.picker(),
        None,
        "with nothing changed Back just closes"
    );
    assert_eq!(state.values().ramp_target, Some(11));
}

#[test]
fn a_format_switch_moves_untouched_targets_and_discard_puts_them_back() {
    let mut state = create();
    let _ = state.update(Action::TapFormat(Format::Commander));
    let _ = state.update(Action::StepTarget(RAMP, Step::Up));
    let _ = state.update(Action::StepTarget(RAMP, Step::Down));
    let draw = CardTarget::Role(TargetRole::Draw);
    let _ = state.update(Action::StepTarget(draw, Step::Up));

    let _ = state.update(Action::OpenPicker(Picker::Format));
    let _ = state.update(Action::TapFormat(Format::Modern));
    assert_eq!(state.values().ramp_target, None, "10 was Commander's");
    assert_eq!(state.values().draw_target, Some(11), "11 was the user's");
    let _ = state.update(Action::DiscardPicker);
    assert_eq!(state.values().ramp_target, Some(10));
    assert_eq!(state.values().draw_target, Some(11));
}

#[test]
fn edit_loads_the_targets_and_sends_only_the_ones_changed() {
    let mut profile = deck_profile("Targets");
    profile.format = Some(Format::Commander);
    profile.ramp_target = Some(12);
    profile.wipe_target = Some(0);
    let saved = FormValues::saved(&profile);
    assert_eq!(saved.target_counts(), [None, Some(12), None, None, Some(0)]);

    let mut current = saved.clone();
    current.ramp_target = None;
    current.removal_target = Some(6);
    let request = current.update_request(&saved).unwrap();
    assert_eq!(request.ramp_target, Patch::Set(None), "a clear is sent");
    assert_eq!(request.removal_target, Patch::Set(Some(6)));
    assert!(request.draw_target.is_unchanged());
    assert!(request.wipe_target.is_unchanged());
    assert!(request.land_target.is_unchanged());

    let request = saved.create_request();
    assert_eq!(request.ramp_target, Some(12));
    assert_eq!(request.wipe_target, Some(0), "0 is sent");
    assert_eq!(request.draw_target, None);
}

/// Off reaches the row, Save and the request; Back and a second press put it back with its number.
#[test]
fn a_target_turned_off_keeps_its_number_and_is_a_change() {
    let mut profile = crate::test_support::deck_profile("Off");
    profile.format = Some(Format::Commander);
    profile.land_target = Some(33);
    let mut state = State::on_targets(&profile);
    let saved = FormValues::saved(&profile);
    assert!(state.values().update_request(&saved).is_none());

    let _ = state.update(Action::ToggleTarget(CardTarget::Lands));
    let row = state.card_targets().remove(0);
    assert!(row.is_off && !row.is_set, "no x on an off row");
    assert_eq!(row.summary, None);
    let request = state.values().update_request(&saved).unwrap();
    assert_eq!(
        serde_json::to_value(&request).unwrap(),
        serde_json::json!({ "targets_off": ["lands"] })
    );

    let _ = state.update(Action::ToggleTarget(CardTarget::Lands));
    let row = state.card_targets().remove(0);
    assert!(!row.is_off && row.is_set);
    assert_eq!(row.value, "33");
    assert!(state.values().update_request(&saved).is_none());

    let mut values = saved;
    values.targets_off.toggle(CardTarget::Lands.kind());
    let _ = values.pick_format(Format::Modern);
    assert!(
        values.targets_off.contains(CardTarget::Lands.kind()),
        "a format change leaves Off alone"
    );
}

#[test]
fn edits_deck_keeps_its_counts_for_the_targets_that_are_off() {
    let mut state = State::new();
    assert!(state.target_bars().is_empty(), "a new deck has none");
    let bars = crate::deck::targets::target_bars(&deck_profile("D"), None);
    let _ = state.update(Action::CountCards(bars.clone()));
    assert_eq!(state.target_bars(), bars);
}

#[test]
fn pauper_commander_results_list_no_banned_card_with_filter_on() {
    let mut drake = card("Crackling Drake");
    drake.scryfall_data.legalities.paupercommander = Some(LegalityKind::NotLegal);
    let mut banned = card("Pradesh Gypsies");
    banned.scryfall_data.legalities.paupercommander = Some(LegalityKind::Banned);
    let mut state = create();
    let _ = state.update(Action::TapFormat(Format::PauperCommander));
    let ticket = type_search(&mut state, Slot::Commander, "dra");
    let _ = state.update(Action::Debounced { ticket });
    let _ = state.update(Action::Searched {
        ticket,
        cards: vec![banned, drake.clone()],
    });
    assert_eq!(
        state.results(Slot::Commander),
        Some(Results::Found(vec![drake]))
    );
}

/// An Edit form in Commander whose `failing` command-zone card did not load, beside the `loading`
/// ones that did, with the failed card's id.
fn edit_missing(failing: Slot, loading: &[(Slot, Card)]) -> (State, Uuid) {
    let missing = Uuid::new_v4();
    let id_of = |slot: Slot| {
        if slot == failing {
            return Some(missing);
        }
        loading
            .iter()
            .find(|(s, _)| *s == slot)
            .map(|(_, c)| c.scryfall_data.id)
    };
    let mut profile = deck_profile("Deck");
    profile.format = Some(Format::Commander);
    profile.commander_id = id_of(Slot::Commander);
    profile.partner_commander_id = id_of(Slot::Partner);
    let (mut state, ticket) = edit_loading(profile.id);
    let fetches = state.update(Action::Loaded {
        ticket,
        profile: Box::new(profile),
    });
    for effect in fetches {
        let Effect::FetchCard { ticket, slot, .. } = effect else {
            panic!("only card fetches follow a load: {effect:?}");
        };
        let reply = match loading.iter().find(|(s, _)| *s == slot) {
            Some((_, card)) => Action::CardLoaded {
                ticket,
                card: Box::new(card.clone()),
            },
            None => Action::Failed { ticket },
        };
        let _ = state.update(reply);
    }
    assert_eq!(state.status(), Status::Ready);
    assert_eq!(names(&state, failing), None);
    (state, missing)
}

fn pick(state: &mut State, slot: Slot, card: Card) {
    let _ = state.update(Action::PickResult {
        slot,
        card: Box::new(card),
    });
}

/// Saves Edit's form and returns the request it sends.
fn sent(state: &mut State) -> HttpUpdateDeckProfile {
    let effects = state.update(Action::Save);
    let [Effect::UpdateDeck { request, .. }] = effects.as_slice() else {
        panic!("Save sends the deck: {effects:?}");
    };
    (**request).clone()
}

#[test]
fn a_format_change_clears_a_commander_that_failed_to_load() {
    let (mut state, _) = edit_missing(Slot::Commander, &[(Slot::Partner, card("Mate"))]);
    let _ = state.update(Action::TapFormat(Format::Modern));
    let request = sent(&mut state);
    assert_eq!(request.commander_id, Patch::Set(None));
    assert_eq!(request.partner_commander_id, Patch::Set(None));
}

#[test]
fn going_back_to_the_first_format_leaves_an_unread_commander_alone() {
    let (mut state, _) = edit_missing(Slot::Commander, &[(Slot::Partner, card("Mate"))]);
    let _ = state.update(Action::TapFormat(Format::Modern));
    let _ = state.update(Action::TapFormat(Format::Commander));
    assert_eq!(names(&state, Slot::Partner).as_deref(), Some("Mate"));
    assert!(!state.has_changes());
}

#[test]
fn a_new_commander_clears_a_partner_that_failed_to_load() {
    let (mut state, _) = edit_missing(Slot::Partner, &[(Slot::Commander, card("Old"))]);
    let new = card("New");
    let new_id = new.scryfall_data.id;
    pick(&mut state, Slot::Commander, new);
    let request = sent(&mut state);
    assert_eq!(request.commander_id, Patch::Set(Some(new_id)));
    assert_eq!(request.partner_commander_id, Patch::Set(None));
}

#[test]
fn a_new_commander_clears_the_loaded_partner_of_one_that_failed() {
    let (mut state, _) = edit_missing(Slot::Commander, &[(Slot::Partner, card("Mate"))]);
    pick(&mut state, Slot::Commander, card("New"));
    assert_eq!(names(&state, Slot::Partner), None);
    assert_eq!(state.display(Slot::Partner), "");
    assert_eq!(sent(&mut state).partner_commander_id, Patch::Set(None));
}

#[test]
fn picking_the_same_commander_again_keeps_its_partner() {
    let (mut state, missing) = edit_missing(Slot::Commander, &[(Slot::Partner, card("Mate"))]);
    let mut same = card("Same");
    same.scryfall_data.id = missing;
    pick(&mut state, Slot::Commander, same);
    assert_eq!(names(&state, Slot::Partner).as_deref(), Some("Mate"));
    assert_eq!(sent(&mut state).partner_commander_id, Patch::Unchanged);
}

#[test]
fn picking_the_new_commander_twice_keeps_the_partner_picked_for_it() {
    let (mut state, _) = edit_missing(Slot::Commander, &[]);
    let new = card("New");
    pick(&mut state, Slot::Commander, new.clone());
    pick(&mut state, Slot::Partner, card("Mate"));
    pick(&mut state, Slot::Commander, new);
    assert_eq!(names(&state, Slot::Partner).as_deref(), Some("Mate"));
}

#[test]
fn a_commander_picked_over_an_unread_one_and_cleared_leaves_none() {
    let (mut state, _) = edit_missing(Slot::Commander, &[]);
    pick(&mut state, Slot::Commander, card("New"));
    let _ = state.update(Action::ClearSlot(Slot::Commander));
    assert!(state.has_unsaved_changes());
    assert_eq!(sent(&mut state).commander_id, Patch::Set(None));
}

#[test]
fn a_name_change_leaves_unread_cards_alone() {
    for (failing, loading) in [
        (Slot::Commander, Slot::Partner),
        (Slot::Partner, Slot::Commander),
    ] {
        let (mut state, _) = edit_missing(failing, &[(loading, card("Loaded"))]);
        assert!(!state.has_changes());
        let _ = state.update(Action::SetName("Renamed".to_owned()));
        let request = sent(&mut state);
        assert_eq!(request.commander_id, Patch::Unchanged, "{failing:?}");
        assert_eq!(
            request.partner_commander_id,
            Patch::Unchanged,
            "{failing:?}"
        );
    }
}

/// A Create form saving a "Partner with" commander while its partner search is still out, with the
/// save's ticket and the search's reply.
fn saving_before_the_partner_lands() -> (State, Ticket, Action) {
    let mut state = create();
    let _ = state.update(Action::SetName("Rascals".to_owned()));
    let _ = state.update(Action::TapFormat(Format::Commander));
    let pir = partner_with("Pir, Imaginative Rascal", "Toothy, Imaginary Friend");
    let reply = Action::PartnerSearched {
        picked: pir.scryfall_data.id,
        mate: "Toothy, Imaginary Friend".to_owned(),
        cards: vec![card("Toothy, Imaginary Friend")],
    };
    let _ = state.update(Action::PickResult {
        slot: Slot::Commander,
        card: Box::new(pir),
    });
    let effects = state.update(Action::Save);
    let [Effect::CreateDeck { ticket, .. }] = effects.as_slice() else {
        panic!("Save sends the deck: {effects:?}");
    };
    let ticket = *ticket;
    (state, ticket, reply)
}

#[test]
fn a_partner_found_while_saving_is_not_said_to_be_selected() {
    let (mut state, _, reply) = saving_before_the_partner_lands();
    assert!(state.update(reply).is_empty());
    assert_eq!(names(&state, Slot::Partner), None);
}

#[test]
fn a_partner_found_while_saving_lands_once_the_save_is_refused() {
    type Refuse = fn(Ticket) -> Action;
    let refusals: [Refuse; 2] = [
        |ticket| Action::Failed { ticket },
        |ticket| Action::NameTaken { ticket },
    ];
    for refuse in refusals {
        let (mut state, ticket, reply) = saving_before_the_partner_lands();
        let _ = state.update(reply);
        let effects = state.update(refuse(ticket));
        assert_eq!(toasts(&effects).len(), 1);
        assert_eq!(
            names(&state, Slot::Partner).as_deref(),
            Some("Toothy, Imaginary Friend")
        );
    }
}

/// The one update `effects` sends: its ticket, its deck and the partner it sets.
fn partner_update(effects: &[Effect]) -> (Ticket, Uuid, Patch<Uuid>) {
    let mut updates: Vec<_> = effects
        .iter()
        .filter_map(|e| {
            if let Effect::UpdateDeck {
                ticket,
                deck_id,
                request,
            } = e
            {
                Some((*ticket, *deck_id, request.partner_commander_id.clone()))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(updates.len(), 1, "{effects:?}");
    updates.remove(0)
}

/// The deck `effects` put in the form's place, when that is all they do.
fn replaced_by(effects: &[Effect]) -> Option<Uuid> {
    match effects {
        [Effect::Replace(Destination::Deck(deck_id))] => Some(*deck_id),
        _ => None,
    }
}

/// Whether `effects` leave the form or make a deck.
fn leaves_or_creates(effects: &[Effect]) -> bool {
    effects.iter().any(|e| {
        matches!(
            e,
            Effect::Navigate(_) | Effect::Replace(_) | Effect::CreateDeck { .. }
        )
    })
}

/// A Create form whose deck was made while its partner search was out, with that deck's id and
/// the ticket of the save that adds the partner.
fn created_before_the_partner_lands() -> (State, Uuid, Ticket) {
    let (mut state, ticket, reply) = saving_before_the_partner_lands();
    let Action::PartnerSearched { cards, .. } = &reply else {
        panic!("{reply:?}");
    };
    let toothy = cards[0].scryfall_data.id;
    let _ = state.update(reply);
    let made = Uuid::new_v4();
    let effects = state.update(Action::Created {
        ticket,
        deck_id: made,
    });
    assert!(!leaves_or_creates(&effects), "{effects:?}");
    assert_eq!(toasts(&effects).len(), 1, "the partner is said to be in");
    let (ticket, deck_id, partner) = partner_update(&effects);
    assert_eq!((deck_id, partner), (made, Patch::Set(Some(toothy))));
    assert!(state.is_saving());
    (state, made, ticket)
}

#[test]
fn a_partner_found_while_edit_saves_is_saved_too() {
    let profile = deck_profile("Rascals");
    let edited = profile.id;
    let mut state = edit_loaded(profile, &[]);
    let _ = state.update(Action::TapFormat(Format::Commander));
    let pir = partner_with("Pir, Imaginative Rascal", "Toothy, Imaginary Friend");
    let picked = pir.scryfall_data.id;
    let toothy = card("Toothy, Imaginary Friend");
    let id = toothy.scryfall_data.id;
    pick(&mut state, Slot::Commander, pir);
    let (ticket, ..) = partner_update(&state.update(Action::Save));
    let _ = state.update(Action::PartnerSearched {
        picked,
        mate: "Toothy, Imaginary Friend".to_owned(),
        cards: vec![toothy],
    });

    let effects = state.update(Action::Updated { ticket });
    assert!(!leaves_or_creates(&effects), "{effects:?}");
    let (ticket, deck_id, partner) = partner_update(&effects);
    assert_eq!((deck_id, partner), (edited, Patch::Set(Some(id))));

    let mut refused = state.clone();
    assert!(!leaves_or_creates(
        &refused.update(Action::Failed { ticket })
    ));
    assert!(refused.has_unsaved_changes(), "the partner still shows");
    assert_eq!(refused.save_label(), Some(SAVE));

    let effects = state.update(Action::Updated { ticket });
    assert_eq!(navigation(&effects), [Destination::Deck(edited)]);
}

#[test]
fn a_partner_found_while_create_saves_is_added_to_the_new_deck() {
    let (mut state, made, ticket) = created_before_the_partner_lands();
    let effects = state.update(Action::Updated { ticket });
    assert_eq!(replaced_by(&effects), Some(made));
    assert!(!state.has_unsaved_changes());
}

#[test]
fn a_new_decks_refused_partner_is_saved_again_to_the_same_deck() {
    let (mut state, made, ticket) = created_before_the_partner_lands();
    let effects = state.update(Action::Failed { ticket });
    assert!(!leaves_or_creates(&effects), "{effects:?}");
    assert!(state.has_unsaved_changes(), "the partner still shows");
    assert_eq!(state.save_label(), Some(SAVE));

    let left = state.clone().update(Action::Back);
    assert_eq!(replaced_by(&left), Some(made));

    let mut without = state.clone();
    let _ = without.update(Action::ClearSlot(Slot::Partner));
    let unchanged = without.update(Action::Save);
    assert_eq!(replaced_by(&unchanged), Some(made), "nothing to save");

    let effects = state.update(Action::Save);
    assert!(!leaves_or_creates(&effects), "{effects:?}");
    let (ticket, deck_id, _) = partner_update(&effects);
    assert_eq!(deck_id, made);
    let saved = state.update(Action::Updated { ticket });
    assert_eq!(replaced_by(&saved), Some(made));
}

#[test]
fn a_search_that_found_no_partner_leaves_the_new_deck_opening() {
    let (mut state, ticket, reply) = saving_before_the_partner_lands();
    let Action::PartnerSearched { picked, mate, .. } = reply else {
        panic!("{reply:?}");
    };
    let _ = state.update(Action::PartnerSearched {
        picked,
        mate,
        cards: Vec::new(),
    });
    let deck_id = Uuid::new_v4();
    let effects = state.update(Action::Created { ticket, deck_id });
    assert_eq!(replaced_by(&effects), Some(deck_id));
}
