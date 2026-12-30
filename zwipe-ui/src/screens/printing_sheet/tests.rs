use super::*;
use crate::card::finish::Finish;
use crate::test_support::card;

/// No effects.
const NONE: [Effect; 0] = [];

/// No printings.
const NO_CARDS: &[Card] = &[];

/// Three printings of one card, all sharing the first one's oracle id.
fn printings() -> Vec<Card> {
    let first = card("Sol Ring");
    let oracle_id = first.scryfall_data.oracle_id;
    let mut all = vec![first, card("Sol Ring"), card("Sol Ring")];
    for printing in &mut all {
        printing.scryfall_data.oracle_id = oracle_id;
    }
    all
}

fn open(state: &mut State, card: &Card) -> Vec<Effect> {
    open_as(state, card, Mode::Pick)
}

fn open_as(state: &mut State, card: &Card, mode: Mode) -> Vec<Effect> {
    state.update(Action::Open {
        printing_id: card.scryfall_data.id,
        oracle_id: card.scryfall_data.oracle_id,
        mode,
    })
}

fn ticket_of(effects: &[Effect]) -> Ticket {
    match effects {
        [Effect::FetchPrintings { ticket, .. }] => *ticket,
        other => panic!("expected one fetch, got {other:?}"),
    }
}

/// A sheet opened on `all[at]` with every printing loaded.
fn loaded_on(mode: Mode, all: &[Card], at: usize) -> State {
    let mut state = State::new(mode, SAVED);
    let ticket = ticket_of(&open_as(&mut state, &all[at], mode));
    let effects = state.update(Action::Loaded {
        ticket,
        printings: all.to_vec(),
    });
    assert_eq!(effects, [Effect::Show(at)]);
    state
}

#[test]
fn a_new_sheet_is_empty_and_not_loading() {
    let state = State::new(Mode::Pick, SAVED);
    assert_eq!(state.status(), Status::Empty);
    assert_eq!(state.printings(), NO_CARDS);
    assert!(state.shows_save());
    assert!(!state.can_save(0));
    assert_eq!(State::default(), state);
}

#[test]
fn a_card_without_an_oracle_id_loads_nothing() {
    let mut lone = card("Token");
    lone.scryfall_data.oracle_id = None;
    let mut state = State::default();
    assert_eq!(open(&mut state, &lone), NONE);
    assert_eq!(state.status(), Status::Empty);
}

#[test]
fn loaded_shows_the_cards_own_printing() {
    let all = printings();
    let state = loaded_on(Mode::Pick, &all, 2);
    assert_eq!(state.status(), Status::Several);
    assert_eq!(state.initial(), 2);
    assert_eq!(state.visible(2), Some(&all[2]));
    assert!(!state.has_changed(2));
}

#[test]
fn a_list_without_the_cards_printing_opens_on_the_first() {
    let all = printings();
    let mut state = State::default();
    let mut elsewhere = all[0].clone();
    elsewhere.scryfall_data.id = Uuid::new_v4();
    let ticket = ticket_of(&open(&mut state, &elsewhere));
    let effects = state.update(Action::Loaded {
        ticket,
        printings: all,
    });
    assert_eq!(effects, [Effect::Show(0)]);
    assert_eq!(state.initial(), 0);
}

#[test]
fn one_printing_is_single() {
    let all = printings();
    let state = loaded_on(Mode::Pick, &all[..1], 0);
    assert_eq!(state.status(), Status::Single);
}

#[test]
fn an_empty_reply_is_empty() {
    let all = printings();
    let mut state = State::default();
    let ticket = ticket_of(&open(&mut state, &all[0]));
    let effects = state.update(Action::Loaded {
        ticket,
        printings: Vec::new(),
    });
    assert_eq!(effects, [Effect::Show(0)]);
    assert_eq!(state.status(), Status::Empty);
    assert!(
        !state.has_changed(1),
        "an empty list never counts as changed"
    );
}

#[test]
fn retry_sends_the_failed_fetch_again_and_the_sheet_recovers() {
    let all = printings();
    let mut state = State::default();
    let first = ticket_of(&open(&mut state, &all[1]));
    assert_eq!(state.update(Action::Failed { ticket: first }), NONE);

    let effects = state.update(Action::Retry);
    let again = ticket_of(&effects);
    assert_ne!(again, first, "a fresh ticket");
    assert!(
        matches!(&effects[..], [Effect::FetchPrintings { oracle_id, .. }] if Some(*oracle_id) == all[1].scryfall_data.oracle_id),
        "{effects:?}"
    );
    assert_eq!(state.status(), Status::Loading);
    assert_eq!(
        state.update(Action::Failed { ticket: first }),
        NONE,
        "the first fetch answering late changes nothing"
    );
    assert_eq!(state.status(), Status::Loading);

    let effects = state.update(Action::Loaded {
        ticket: again,
        printings: all.clone(),
    });
    assert_eq!(
        effects,
        [Effect::Show(1)],
        "opens on the card's own printing"
    );
    assert_eq!(state.status(), Status::Several);
    assert_eq!(state.update(Action::Retry), NONE, "nothing failed");
}

#[test]
fn a_retry_can_fail_again_and_be_retried() {
    let all = printings();
    let mut state = State::default();
    let ticket = ticket_of(&open(&mut state, &all[0]));
    assert_eq!(state.update(Action::Failed { ticket }), NONE);
    let ticket = ticket_of(&state.update(Action::Retry));
    assert_eq!(state.update(Action::Failed { ticket }), NONE);
    assert_eq!(state.status(), Status::Failed);
    assert!(matches!(
        state.update(Action::Retry)[..],
        [Effect::FetchPrintings { .. }]
    ));
}

#[test]
fn opening_another_card_after_a_failure_fetches_that_card() {
    let all = printings();
    let mut state = State::default();
    let ticket = ticket_of(&open(&mut state, &all[0]));
    assert_eq!(state.update(Action::Failed { ticket }), NONE);
    let other = card("Arcane Signet");
    let effects = open(&mut state, &other);
    assert!(
        matches!(&effects[..], [Effect::FetchPrintings { oracle_id, .. }] if Some(*oracle_id) == other.scryfall_data.oracle_id),
        "{effects:?}"
    );
    assert_eq!(state.status(), Status::Loading);
}

#[test]
fn a_new_sheet_retries_nothing() {
    let mut state = State::default();
    assert_eq!(state.update(Action::Retry), NONE);
    assert_eq!(state.status(), Status::Empty);
}

#[test]
fn reopening_after_a_printing_swap_rewinds_to_the_new_one() {
    let all = printings();
    let mut state = loaded_on(Mode::Pick, &all, 0);
    assert_eq!(open(&mut state, &all[2]), [Effect::Rewind(2)]);
    assert_eq!(state.initial(), 2);
}

#[test]
fn opening_on_another_card_fetches_again() {
    let all = printings();
    let mut state = loaded_on(Mode::Pick, &all, 0);
    let other = card("Arcane Signet");
    let ticket = ticket_of(&open(&mut state, &other));
    assert_eq!(state.status(), Status::Loading);
    let effects = state.update(Action::Loaded {
        ticket,
        printings: vec![other.clone()],
    });
    assert_eq!(effects, [Effect::Show(0)]);
    assert_eq!(state.printings(), [other]);
}

#[test]
fn a_late_reply_is_ignored() {
    let all = printings();
    let mut state = State::default();
    let older = ticket_of(&open(&mut state, &all[0]));
    let newer = ticket_of(&open(&mut state, &all[0]));
    assert_eq!(
        state.update(Action::Loaded {
            ticket: older,
            printings: vec![all[2].clone()],
        }),
        NONE
    );
    assert_eq!(state.update(Action::Failed { ticket: older }), NONE);
    assert_eq!(state.status(), Status::Loading);
    let effects = state.update(Action::Loaded {
        ticket: newer,
        printings: all.clone(),
    });
    assert_eq!(effects, [Effect::Show(0)]);
    assert_eq!(state.printings(), all.as_slice());
}

#[test]
fn back_on_the_opening_printing_closes_quietly() {
    let all = printings();
    let mut state = loaded_on(Mode::Pick, &all, 1);
    assert_eq!(state.update(Action::Back { at: 1 }), [Effect::Close]);
    assert_eq!(state.update(Action::Dismiss { at: 1 }), [Effect::Close]);
}

#[test]
fn back_on_another_printing_toasts_unchanged_as_info() {
    let all = printings();
    let mut state = loaded_on(Mode::Pick, &all, 1);
    assert_eq!(
        state.update(Action::Back { at: 0 }),
        [
            Effect::Toast(Toast::quick(ToastKind::Info, UNCHANGED)),
            Effect::Close
        ]
    );
}

#[test]
fn dismissing_on_another_printing_toasts_unchanged_as_a_warning() {
    let all = printings();
    let mut state = loaded_on(Mode::Pick, &all, 1);
    assert_eq!(
        state.update(Action::Dismiss { at: 2 }),
        [
            Effect::Toast(Toast::quick(ToastKind::Warning, UNCHANGED)),
            Effect::Close
        ]
    );
}

#[test]
fn read_only_never_toasts_or_saves() {
    let all = printings();
    let mut state = loaded_on(Mode::ReadOnly, &all, 0);
    assert!(!state.shows_save());
    assert!(!state.can_save(1));
    assert_eq!(state.update(Action::Back { at: 1 }), [Effect::Close]);
    assert_eq!(state.update(Action::Dismiss { at: 1 }), [Effect::Close]);
    assert_eq!(state.update(Action::Save { at: 1 }), NONE);
}

#[test]
fn save_picks_the_showing_printing_toasts_and_closes() {
    let all = printings();
    let mut state = loaded_on(Mode::Pick, &all, 0);
    assert!(state.can_save(2));
    assert_eq!(
        state.update(Action::Save { at: 2 }),
        [
            Effect::Pick(Box::new(all[2].clone())),
            Effect::Toast(Toast::quick(ToastKind::Info, SAVED)),
            Effect::Close
        ]
    );
}

#[test]
fn save_toasts_the_hosts_own_message() {
    let all = printings();
    let mut state = State::new(Mode::Pick, "Printing swapped");
    let ticket = ticket_of(&open(&mut state, &all[0]));
    let _ = state.update(Action::Loaded {
        ticket,
        printings: all.clone(),
    });
    let effects = state.update(Action::Save { at: 1 });
    assert_eq!(
        effects.get(1),
        Some(&Effect::Toast(Toast::quick(
            ToastKind::Info,
            "Printing swapped"
        )))
    );
}

#[test]
fn save_does_nothing_on_the_opening_printing_or_past_the_list() {
    let all = printings();
    let mut state = loaded_on(Mode::Pick, &all, 0);
    assert!(!state.can_save(0));
    assert_eq!(state.update(Action::Save { at: 0 }), NONE);
    assert!(!state.can_save(9));
    assert_eq!(state.update(Action::Save { at: 9 }), NONE);
}

/// `card` with no image URL anywhere: a printing whose image is gone, which shows as its stock
/// card.
fn imageless(mut card: Card) -> Card {
    card.scryfall_data.image_uris = None;
    card.scryfall_data.card_faces = None;
    card
}

#[test]
fn printings_with_no_image_drop_out_of_the_choice() {
    let mut all = printings();
    all[1] = imageless(all[1].clone());
    let shown = shown_printings(&all, all[0].scryfall_data.id);
    let ids: Vec<Uuid> = shown.iter().map(|c| c.scryfall_data.id).collect();
    assert_eq!(
        ids,
        [all[0].scryfall_data.id, all[2].scryfall_data.id],
        "in their order, the imageless one gone"
    );
}

#[test]
fn the_printing_a_deck_has_stays_even_with_no_image() {
    let mut all = printings();
    all[1] = imageless(all[1].clone());
    let shown = shown_printings(&all, all[1].scryfall_data.id);
    assert_eq!(shown.len(), 3, "the selected stock card stays where it was");
    assert_eq!(shown[1].scryfall_data.id, all[1].scryfall_data.id);
}

#[test]
fn a_card_with_no_image_on_any_printing_keeps_them_all() {
    let all: Vec<Card> = printings().into_iter().map(imageless).collect();
    assert_eq!(shown_printings(&all, all[0].scryfall_data.id).len(), 3);
}

#[test]
fn the_sheet_hides_imageless_printings_but_the_one_it_opened_on_even_from_its_cache() {
    let mut all = printings();
    all[2] = imageless(all[2].clone());
    let mut state = loaded_on(Mode::Pick, &all, 0);
    assert_eq!(state.printings().len(), 2, "the stock card hidden");
    // Reopened on the stock card itself (the deck's printing), from the cache.
    let effects = open(&mut state, &all[2]);
    assert_eq!(
        effects,
        vec![Effect::Rewind(2)],
        "it opens on the stock card"
    );
    assert_eq!(state.printings().len(), 3, "which shows, being the deck's");
}

/// [`printings`], the first sold nonfoil and foil, the second foil only, the third nonfoil only.
fn finished_printings() -> Vec<Card> {
    let mut all = printings();
    for (printing, finishes) in
        all.iter_mut()
            .zip([&["nonfoil", "foil"][..], &["foil"][..], &["nonfoil"][..]])
    {
        printing.scryfall_data.finishes = finishes.iter().map(|f| (*f).to_owned()).collect();
    }
    all
}

#[test]
fn a_finish_chosen_on_the_opened_printing_is_a_change_saved_as_a_copy() {
    let all = finished_printings();
    let mut state = loaded_on(Mode::PickCopy(CardFinish::Nonfoil), &all, 0);
    assert!(!state.can_save(0));
    let _ = state.update(Action::ChooseFinish(CardFinish::Foil));
    assert_eq!(state.shown_finish(0), Some(CardFinish::Foil));
    assert!(state.can_save(0));
    let effects = state.update(Action::Save { at: 0 });
    assert_eq!(
        effects.first(),
        Some(&Effect::PickCopy(
            Box::new(all[0].clone()),
            CardFinish::Foil
        ))
    );
}

#[test]
fn reopening_on_the_finish_just_saved_is_no_change() {
    let all = finished_printings();
    let mut state = loaded_on(Mode::PickCopy(CardFinish::Nonfoil), &all, 0);
    let _ = state.update(Action::ChooseFinish(CardFinish::Foil));
    let _ = state.update(Action::Save { at: 0 });

    let _ = open_as(&mut state, &all[0], Mode::PickCopy(CardFinish::Foil));
    assert_eq!(state.shown_finish(0), Some(CardFinish::Foil));
    assert!(!state.can_save(0), "the copy is foil already");
    let _ = state.update(Action::ChooseFinish(CardFinish::Nonfoil));
    assert!(state.can_save(0), "back to nonfoil is a change");
}

#[test]
fn each_printing_shows_the_chosen_finish_where_it_is_sold_in_it() {
    let all = finished_printings();
    let mut state = loaded_on(Mode::PickCopy(CardFinish::Nonfoil), &all, 0);
    assert_eq!(state.shown_finish(1), Some(CardFinish::Foil), "foil only");
    let _ = state.update(Action::ChooseFinish(CardFinish::Foil));
    assert_eq!(
        state.shown_finish(2),
        Some(CardFinish::Nonfoil),
        "nonfoil only"
    );
    assert_eq!(
        state.shown_finish(0),
        Some(CardFinish::Foil),
        "back on one sold in foil"
    );
}

/// How each printing of `all` shines in the cover flow of `state`.
fn flow_shines(state: &State, all: &[Card]) -> Vec<Finish> {
    all.iter()
        .map(|c| Finish::shown(&c.scryfall_data, state.flow_finish()))
        .collect()
}

#[test]
fn with_foil_on_every_printing_in_the_flow_sold_in_foil_shines_not_just_the_middle() {
    let all = finished_printings();
    let mut state = loaded_on(Mode::PickCopy(CardFinish::Nonfoil), &all, 0);
    assert_eq!(
        flow_shines(&state, &all),
        [Finish::Matte, Finish::Foil, Finish::Matte],
        "nonfoil: only the foil-only printing shines"
    );
    let _ = state.update(Action::ChooseFinish(CardFinish::Foil));
    assert_eq!(
        flow_shines(&state, &all),
        [Finish::Foil, Finish::Foil, Finish::Matte],
        "foil: each printing sold in foil shines; the nonfoil-only one stays plain"
    );
    let _ = state.update(Action::ChooseFinish(CardFinish::Nonfoil));
    assert_eq!(
        flow_shines(&state, &all),
        [Finish::Matte, Finish::Foil, Finish::Matte],
        "foil off again"
    );
}

#[test]
fn a_sheet_that_picks_no_copy_shines_each_printing_as_its_default() {
    let all = finished_printings();
    let mut state = loaded_on(Mode::Pick, &all, 0);
    let _ = state.update(Action::ChooseFinish(CardFinish::Foil));
    assert_eq!(state.flow_finish(), None);
    assert_eq!(
        flow_shines(&state, &all),
        [Finish::Matte, Finish::Foil, Finish::Matte]
    );
}

#[test]
fn a_plain_pick_ignores_finish_chips() {
    let all = finished_printings();
    let mut state = loaded_on(Mode::Pick, &all, 0);
    let _ = state.update(Action::ChooseFinish(CardFinish::Foil));
    assert!(!state.can_save(0));
    assert!(!state.picks_copy());
}

#[test]
fn a_printing_shows_a_toggle_for_each_shiny_finish_it_can_switch_to() {
    use CardFinish::{Etched, Foil, Nonfoil};
    let cases: [(&[CardFinish], &[CardFinish]); 7] = [
        (&[Nonfoil, Foil, Etched], &[Foil, Etched]),
        (&[Nonfoil, Foil], &[Foil]),
        (&[Nonfoil, Etched], &[Etched]),
        (&[Foil, Etched], &[Foil, Etched]),
        (&[Nonfoil], &[]),
        (&[Foil], &[]),
        (&[Etched], &[]),
    ];
    for (sold, want) in cases {
        assert_eq!(finish_toggles(sold), want, "sold in {sold:?}");
    }
}

#[test]
fn a_copy_carries_its_finish_only_from_a_printing_that_offered_a_choice() {
    let all = finished_printings();
    let both = &all[0].scryfall_data;
    let foil_only = &all[1].scryfall_data;
    assert_eq!(
        carried_finish(Some(CardFinish::Foil), both),
        Some(CardFinish::Foil)
    );
    assert_eq!(carried_finish(Some(CardFinish::Foil), foil_only), None);
    let mut state = loaded_on(Mode::PickCopy(CardFinish::Foil), &all, 1);
    assert_eq!(
        state.shown_finish(0),
        Some(CardFinish::Nonfoil),
        "stepping off a foil-only copy shows the next printing's own default"
    );
    let _ = state.update(Action::ChooseFinish(CardFinish::Foil));
    assert_eq!(
        state.shown_finish(0),
        Some(CardFinish::Foil),
        "a chip's choice carries"
    );
}

#[test]
fn the_sheet_keeps_every_toggle_any_printing_shows() {
    let all = finished_printings();
    assert_eq!(
        sheet_toggles(&all),
        [CardFinish::Foil],
        "only the first switches, to foil"
    );
    let one_finish = all.get(1..).unwrap_or_default();
    assert!(
        sheet_toggles(one_finish).is_empty(),
        "single-finish printings switch to nothing"
    );
}

#[test]
fn a_toggle_turns_on_alone_and_turns_off_to_nonfoil() {
    use CardFinish::{Etched, Foil, Nonfoil};
    let all = [Nonfoil, Foil, Etched];
    assert_eq!(toggle_finish(Nonfoil, Foil, &all), Foil, "foil turns on");
    assert_eq!(
        toggle_finish(Foil, Etched, &all),
        Etched,
        "etched on turns foil off"
    );
    assert_eq!(
        toggle_finish(Etched, Etched, &all),
        Nonfoil,
        "etched off is nonfoil"
    );
    assert_eq!(
        toggle_finish(Foil, Foil, &[Nonfoil, Foil]),
        Nonfoil,
        "foil off is nonfoil"
    );
}

#[test]
fn with_no_nonfoil_turning_one_toggle_off_turns_the_other_on() {
    use CardFinish::{Etched, Foil};
    let pair = [Foil, Etched];
    assert_eq!(toggle_finish(Foil, Foil, &pair), Etched);
    assert_eq!(toggle_finish(Etched, Etched, &pair), Foil);
    assert_eq!(toggle_finish(Foil, Etched, &pair), Etched);
}

/// Sol Ring loaded, Arcane Signet asked for, then Sol Ring opened again with Signet's reply out.
fn reopened() -> (State, Ticket) {
    let rings = printings();
    let mut state = loaded_on(Mode::Pick, &rings, 0);
    let late = ticket_of(&open(&mut state, &card("Arcane Signet")));
    let _ = open(&mut state, &rings[0]);
    (state, late)
}

#[test]
fn another_cards_late_reply_leaves_the_reopened_cards_printings() {
    let (mut state, late) = reopened();
    let _ = state.update(Action::Loaded {
        ticket: late,
        printings: vec![card("Arcane Signet"), card("Arcane Signet")],
    });
    let names: Vec<&str> = state
        .printings()
        .iter()
        .map(|c| c.scryfall_data.name.as_str())
        .collect();
    assert_eq!(names, ["Sol Ring"; 3]);
    let saved = state.update(Action::Save { at: 1 });
    assert!(
        matches!(&saved[..], [Effect::Pick(c), ..] if c.scryfall_data.name == "Sol Ring"),
        "{saved:?}"
    );
}

#[test]
fn another_cards_late_failure_leaves_the_reopened_card_up() {
    let (mut state, late) = reopened();
    let _ = state.update(Action::Failed { ticket: late });
    assert_eq!(state.status(), Status::Several);
}

/// Sol Ring loaded, then Arcane Signet opened with its fetch out, and that fetch's ticket.
fn opened_on_another() -> (State, Vec<Card>, Ticket) {
    let rings = printings();
    let mut state = loaded_on(Mode::Pick, &rings, 0);
    let ticket = ticket_of(&open(&mut state, &card("Arcane Signet")));
    (state, rings, ticket)
}

/// Asserts the sheet holds no printing, saves none and closes without a toast.
fn assert_holds_nothing(state: &mut State) {
    assert_eq!(state.printings(), NO_CARDS);
    assert_eq!(state.visible(1), None);
    assert!(!state.can_save(1));
    assert_eq!(state.update(Action::Save { at: 1 }), NONE);
    assert_eq!(state.update(Action::Back { at: 1 }), [Effect::Close]);
}

#[test]
fn a_failed_load_leaves_nothing_to_save() {
    let (mut state, _, ticket) = opened_on_another();
    assert_eq!(state.update(Action::Failed { ticket }), NONE);
    assert_eq!(state.status(), Status::Failed);
    assert_holds_nothing(&mut state);
}

#[test]
fn a_load_still_out_leaves_nothing_to_save() {
    let (mut state, _, _) = opened_on_another();
    assert_eq!(state.status(), Status::Loading);
    assert_holds_nothing(&mut state);
}

#[test]
fn the_first_card_comes_back_without_a_fetch_after_another_fails() {
    let (mut state, rings, ticket) = opened_on_another();
    let _ = state.update(Action::Failed { ticket });
    assert_eq!(open(&mut state, &rings[1]), [Effect::Rewind(1)]);
    assert_eq!(state.status(), Status::Several);
    assert_eq!(state.printings(), rings);
}
