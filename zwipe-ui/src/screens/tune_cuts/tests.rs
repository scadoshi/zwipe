use chrono::Utc;
use zwipe_core::domain::deck::{Board, Deck, Quantity};
use zwipe_core::http::contracts::tune::{TuneChart, TuneRatingReason, TuneVerdict};

use super::*;
use crate::stores::undo::UndoAction;
use crate::test_support::{card, deck, deck_profile};

/// A deck of `names`, one copy each on the main board.
fn deck_of(names: &[&str]) -> Deck {
    deck(
        deck_profile("Trim"),
        names.iter().map(|name| card(name)).collect(),
    )
}

/// The printing ID of the deck's card `name`.
fn id_of(built: &Deck, name: &str) -> Uuid {
    let mut entries = built.entries.iter();
    entries
        .find(|e| e.card.scryfall_data.name == name)
        .map_or_else(
            || panic!("no {name} in the deck"),
            |e| e.card.scryfall_data.id,
        )
}

/// A cut of the deck's card `name`.
fn cut(built: &Deck, name: &str) -> HttpTuneCut {
    HttpTuneCut {
        scryfall_data_id: id_of(built, name),
        reason: format!("{name} does little here, so it rarely earns its slot."),
        charts: vec![TuneChart::ManaCurve],
        rated: false,
        verdict: None,
    }
}

/// A reading of a run in state `ended` and `stage` with `cuts` passed so far.
fn reading(ended: TuneRunState, stage: TuneStage, cuts: Vec<HttpTuneCut>) -> HttpTuneRun {
    HttpTuneRun {
        state: ended,
        stage,
        candidates: 7,
        checked: 2,
        to_check: 6,
        started_at: Utc::now(),
        cuts,
        adds: Vec::new(),
        runs_left: 2,
        failure: None,
    }
}

/// The ticket of the request in `effects` that asks for cuts or reads a run.
fn run_ticket(effects: &[Effect]) -> Ticket {
    effects
        .iter()
        .find_map(|e| match e {
            Effect::AskCuts { ticket, .. } | Effect::ReadRun { ticket, .. } => Some(*ticket),
            Effect::Record { .. }
            | Effect::Rate { .. }
            | Effect::FetchCard { .. }
            | Effect::Pile(_) => None,
        })
        .unwrap_or_else(|| panic!("no run request in {effects:?}"))
}

/// The ticket of the pile's first request in `effects`.
fn pile_ticket(effects: &[Effect]) -> Ticket {
    effects
        .iter()
        .find_map(|e| match e {
            Effect::Pile(
                remove_cards::Effect::FetchDeck { ticket, .. }
                | remove_cards::Effect::DeleteDeckCard { ticket, .. }
                | remove_cards::Effect::RestoreDeckCard { ticket, .. }
                | remove_cards::Effect::TakeUndo { ticket, .. },
            ) => Some(*ticket),
            Effect::Pile(_)
            | Effect::AskCuts { .. }
            | Effect::ReadRun { .. }
            | Effect::FetchCard { .. }
            | Effect::Record { .. }
            | Effect::Rate { .. } => None,
        })
        .unwrap_or_else(|| panic!("no pile request in {effects:?}"))
}

/// What the screen told the server, in order.
fn recorded(effects: &[Effect]) -> Vec<(Uuid, TuneAction)> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::Record {
                card_id, action, ..
            } => Some((*card_id, *action)),
            Effect::Pile(_)
            | Effect::AskCuts { .. }
            | Effect::ReadRun { .. }
            | Effect::Rate { .. }
            | Effect::FetchCard { .. } => None,
        })
        .collect()
}

/// The names on the end screen's list, a card still on its way as `?`.
fn listed(state: &State) -> Vec<String> {
    let name = |row: CutRow| match row {
        CutRow::Card { card, .. } => card.scryfall_data.name.clone(),
        CutRow::Loading(_) => "?".to_owned(),
    };
    state.cut_rows().into_iter().map(name).collect()
}

/// The cards `effects` ask to be fetched for the end screen's list.
fn fetched(effects: &[Effect]) -> Vec<Uuid> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::FetchCard { card_id } => Some(*card_id),
            Effect::Pile(_)
            | Effect::AskCuts { .. }
            | Effect::ReadRun { .. }
            | Effect::Record { .. }
            | Effect::Rate { .. } => None,
        })
        .collect()
}

/// A screen opened on `built` with the deck in and the cuts asked for, and the ask's ticket.
fn opened(built: &Deck) -> (State, Ticket) {
    let mut state = State::new();
    let effects = state.update(Action::Open {
        deck_id: built.deck_profile.id,
        parked: None,
    });
    assert!(
        !effects
            .iter()
            .any(|e| matches!(e, Effect::Pile(remove_cards::Effect::OfferHint(_)))),
        "Remove's hint is not offered here: {effects:?}"
    );
    assert!(
        !effects.iter().any(|e| matches!(e, Effect::AskCuts { .. })),
        "no run is asked for before the deck is in: {effects:?}"
    );
    let loaded = load(&mut state, &effects, built);
    assert!(
        matches!(loaded.as_slice(), [Effect::AskCuts { .. }]),
        "the deck coming in asks for the cuts and nothing else: {loaded:?}"
    );
    (state, run_ticket(&loaded))
}

/// Hands `state` the deck `built` for the fetch in `effects`, and returns what that asks for.
fn load(state: &mut State, effects: &[Effect], built: &Deck) -> Vec<Effect> {
    state.update(Action::Pile(Box::new(remove_cards::Action::Loaded {
        ticket: pile_ticket(effects),
        deck: Box::new(built.clone()),
    })))
}

/// Fails the deck fetch in `effects`.
fn fail_load(state: &mut State, effects: &[Effect]) -> Vec<Effect> {
    state.update(Action::Pile(Box::new(remove_cards::Action::Failed {
        ticket: pile_ticket(effects),
    })))
}

/// A screen showing the saved answer `names` for `built`.
fn with_saved(built: &Deck, names: &[&str]) -> State {
    let (mut state, ticket) = opened(built);
    let effects = state.update(Action::Asked {
        ticket,
        reply: Box::new(HttpTuneCuts::Cuts {
            run_id: Uuid::from_u128(7),
            cuts: names.iter().map(|name| cut(built, name)).collect(),
            runs_left: 2,
            fresh: false,
        }),
    });
    assert_eq!(effects, Vec::new(), "a saved answer asks for nothing more");
    state
}

/// The name of the card the view shows.
fn top(state: &State) -> Option<String> {
    state.current().map(|c| c.scryfall_data.name.clone())
}

#[test]
fn a_saved_answer_shows_its_first_cut_with_the_count_and_no_bar() {
    let built = deck_of(&["Ant", "Bat", "Cat", "Dog"]);
    let state = with_saved(&built, &["Cat", "Ant"]);
    assert_eq!(top(&state).as_deref(), Some("Cat"));
    assert_eq!(state.view(), View::Card(Box::new(cut(&built, "Cat"))));
    assert_eq!(state.count(), Some((1, 2)));
    assert_eq!(state.steps(), None);
    assert_eq!(state.status_line(), None);
    assert!(!state.running());
}

#[test]
fn the_deck_drawer_is_titled_cuts_from_the_deck() {
    let built = deck_of(&["Colossus", "Bear", "Elf"]);
    let state = with_saved(&built, &["Colossus", "Bear"]);
    let drawer = state.drawer().expect("the deck is in");
    assert_eq!(drawer.title(), "Cuts from Trim");
    assert_eq!(
        state.pile_state().drawer().map(|d| d.verb),
        Some(Verb::RemoveFrom),
        "Remove's own drawer keeps its verb"
    );
}

#[test]
fn keeping_and_cutting_walk_the_list_to_the_end_and_tell_the_server() {
    let built = deck_of(&["Ant", "Bat", "Cat", "Dog"]);
    let mut state = with_saved(&built, &["Cat", "Ant", "Dog"]);
    let kept = state.update(Action::Keep);
    assert_eq!(recorded(&kept), [(id_of(&built, "Cat"), TuneAction::Keep)]);
    assert_eq!(top(&state).as_deref(), Some("Ant"));
    assert_eq!(state.count(), Some((2, 3)));

    let cut_it = state.update(Action::Cut);
    assert!(
        cut_it.iter().any(|e| matches!(
            e,
            Effect::Pile(remove_cards::Effect::DeleteDeckCard { card_id, .. })
                if *card_id == id_of(&built, "Ant")
        )),
        "a cut is Remove's delete: {cut_it:?}"
    );
    assert_eq!(recorded(&cut_it), [(id_of(&built, "Ant"), TuneAction::Cut)]);
    assert!(
        !cut_it
            .iter()
            .any(|e| matches!(e, Effect::Pile(remove_cards::Effect::Confirm(_)))),
        "Remove's Boards row word is not said here: {cut_it:?}"
    );
    assert_eq!(top(&state).as_deref(), Some("Dog"));

    drop(state.update(Action::Cut));
    assert_eq!(state.view(), View::End { cut: 2 });
    assert_eq!(top(&state), None, "a kept card doesn't come round again");
    assert!(state.can_undo());
    assert_eq!(state.parked(), None, "nothing is left to pick up");
}

#[test]
fn undoing_a_keep_brings_the_card_back_and_says_so() {
    let built = deck_of(&["Ant", "Bat", "Cat"]);
    let mut state = with_saved(&built, &["Cat", "Ant"]);
    drop(state.update(Action::Keep));
    drop(state.update(Action::Keep));
    assert_eq!(state.view(), View::End { cut: 0 });
    let undone = state.update(Action::Undo);
    assert_eq!(
        recorded(&undone),
        [(id_of(&built, "Ant"), TuneAction::Undo)]
    );
    assert_eq!(top(&state).as_deref(), Some("Ant"));
    assert_eq!(state.count(), Some((2, 2)));
}

#[test]
fn undo_with_nothing_decided_tells_the_server_nothing() {
    let built = deck_of(&["Ant", "Bat"]);
    let mut state = with_saved(&built, &["Ant"]);
    assert_eq!(recorded(&state.update(Action::Undo)), []);
    assert_eq!(top(&state).as_deref(), Some("Ant"));
}

#[test]
fn opening_the_reason_is_recorded_for_the_card_on_top() {
    let built = deck_of(&["Ant", "Bat"]);
    let mut state = with_saved(&built, &["Bat"]);
    assert_eq!(
        recorded(&state.update(Action::More)),
        [(id_of(&built, "Bat"), TuneAction::More)]
    );
}

#[test]
fn a_run_is_read_until_it_ends_and_its_cuts_show_as_they_land() {
    let built = deck_of(&["Ant", "Bat", "Cat"]);
    let (mut state, ticket) = opened(&built);
    assert_eq!(state.view(), View::Waiting);
    assert_eq!(state.status_line().as_deref(), Some(READING));

    let effects = state.update(Action::Asked {
        ticket,
        reply: Box::new(HttpTuneCuts::Running {
            run_id: Uuid::from_u128(9),
            runs_left: 2,
        }),
    });
    let [Effect::ReadRun { ticket, wait, .. }] = effects.as_slice() else {
        panic!("a new run is read at once: {effects:?}");
    };
    assert!(!wait);
    assert_eq!(state.count(), None, "no count while more may come");

    let picking = reading(TuneRunState::Running, TuneStage::Picking, Vec::new());
    let effects = state.update(Action::Read {
        ticket: *ticket,
        run: Box::new(HttpTuneRun {
            candidates: 4,
            ..picking
        }),
    });
    let [Effect::ReadRun { ticket, wait, .. }] = effects.as_slice() else {
        panic!("a running run is read again: {effects:?}");
    };
    assert!(wait, "a second apart");
    assert_eq!(state.status_line().as_deref(), Some(PICKING));
    let steps = state.steps().expect("a run shows its bar");
    assert_eq!(steps.map(|s| s.done), [true, false, false]);
    assert_eq!(steps.map(|s| s.percent), [100, 50, 0]);

    let effects = state.update(Action::Read {
        ticket: *ticket,
        run: Box::new(reading(
            TuneRunState::Running,
            TuneStage::Checking,
            vec![cut(&built, "Bat")],
        )),
    });
    assert_eq!(top(&state).as_deref(), Some("Bat"));
    assert_eq!(state.status_line(), None, "the words go once a card lands");
    assert!(state.running(), "its row stays");
    assert_eq!(state.count(), None);
    assert_eq!(
        state.steps().map(|s| s.map(|s| s.percent)),
        Some([100, 100, 33])
    );

    // Swiped past everything that has arrived: the ghosts show until the next one lands.
    drop(state.update(Action::Keep));
    assert_eq!(state.view(), View::Waiting);
    assert_eq!(
        state.parked().map(|p| (p.shown.len(), p.decided)),
        Some((1, 1))
    );

    let done = state.update(Action::Read {
        ticket: run_ticket(&effects),
        run: Box::new(reading(
            TuneRunState::Done,
            TuneStage::Checking,
            vec![cut(&built, "Bat"), cut(&built, "Cat")],
        )),
    });
    assert_eq!(done, Vec::new(), "a finished run is read no more");
    assert_eq!(top(&state).as_deref(), Some("Cat"));
    assert_eq!(state.count(), Some((2, 2)));
    assert_eq!(state.steps().map(|s| s.map(|s| s.done)), Some([true; 3]));
}

#[test]
fn the_bar_never_moves_backward() {
    let built = deck_of(&["Ant"]);
    let (mut state, ticket) = opened(&built);
    let effects = state.update(Action::Asked {
        ticket,
        reply: Box::new(HttpTuneCuts::Running {
            run_id: Uuid::from_u128(9),
            runs_left: 2,
        }),
    });
    let effects = state.update(Action::Read {
        ticket: run_ticket(&effects),
        run: Box::new(reading(
            TuneRunState::Running,
            TuneStage::Checking,
            Vec::new(),
        )),
    });
    let before = state.steps();
    drop(state.update(Action::Read {
        ticket: run_ticket(&effects),
        run: Box::new(HttpTuneRun {
            checked: 0,
            ..reading(TuneRunState::Running, TuneStage::Picking, Vec::new())
        }),
    }));
    assert_eq!(state.steps(), before);
    assert_eq!(state.status_line().as_deref(), Some("Checking 2/6"));
}

#[test]
fn checks_started_late_never_take_the_bar_or_the_fraction_back() {
    let built = deck_of(&["Ant"]);
    let (mut state, ticket) = opened(&built);
    let mut effects = state.update(Action::Asked {
        ticket,
        reply: Box::new(HttpTuneCuts::Running {
            run_id: Uuid::from_u128(9),
            runs_left: 2,
        }),
    });
    // Two checks land, then the run asks for more cuts and starts three more.
    let mut shown = Vec::new();
    for (checked, to_check) in [(1, 2), (2, 2), (2, 5), (3, 5), (4, 5), (5, 5)] {
        effects = state.update(Action::Read {
            ticket: run_ticket(&effects),
            run: Box::new(HttpTuneRun {
                checked,
                to_check,
                ..reading(TuneRunState::Running, TuneStage::Checking, Vec::new())
            }),
        });
        let third = state.steps().map(|steps| steps.map(|s| s.percent)[2]);
        shown.push((state.status_line().unwrap_or_default(), third));
    }
    let lines: Vec<&str> = shown.iter().map(|(line, _)| line.as_str()).collect();
    assert_eq!(
        lines,
        [
            "Checking 1/2",
            "Checking 2/2",
            "Checking 2/2",
            "Checking 2/2",
            "Checking 2/2",
            "Checking 5/5"
        ]
    );
    let fills: Vec<Option<u8>> = shown.iter().map(|(_, fill)| *fill).collect();
    assert!(fills.is_sorted(), "the third step only grows: {fills:?}");
    assert_eq!(fills.first(), Some(&Some(50)));
}

#[test]
fn checks_started_while_picking_show_once_the_run_checks() {
    let built = deck_of(&["Ant"]);
    let (mut state, ticket) = opened(&built);
    let effects = state.update(Action::Asked {
        ticket,
        reply: Box::new(HttpTuneCuts::Running {
            run_id: Uuid::from_u128(9),
            runs_left: 2,
        }),
    });
    let effects = state.update(Action::Read {
        ticket: run_ticket(&effects),
        run: Box::new(HttpTuneRun {
            checked: 1,
            to_check: 1,
            ..reading(TuneRunState::Running, TuneStage::Picking, Vec::new())
        }),
    });
    assert_eq!(state.status_line().as_deref(), Some(PICKING));
    drop(state.update(Action::Read {
        ticket: run_ticket(&effects),
        run: Box::new(HttpTuneRun {
            checked: 1,
            to_check: 4,
            ..reading(TuneRunState::Running, TuneStage::Checking, Vec::new())
        }),
    }));
    assert_eq!(state.status_line().as_deref(), Some("Checking 1/4"));
    assert_eq!(
        state.steps().map(|s| s.map(|s| s.percent)),
        Some([100, 100, 25])
    );
}

#[test]
fn the_end_lists_the_cards_cut_in_the_order_they_went() {
    let built = deck_of(&["Ant", "Bat", "Cat", "Dog"]);
    let mut state = with_saved(&built, &["Dog", "Ant", "Cat"]);
    drop(state.update(Action::Cut));
    drop(state.update(Action::Keep));
    let last = state.update(Action::Cut);
    assert_eq!(state.view(), View::End { cut: 2 });
    assert_eq!(
        listed(&state),
        ["Dog", "Cat"],
        "the kept card is not listed"
    );
    assert_eq!(
        fetched(&last),
        Vec::<Uuid>::new(),
        "every card was in the deck this visit"
    );
}

#[test]
fn an_undo_from_the_end_takes_the_card_back_off_the_list() {
    let built = deck_of(&["Ant", "Bat", "Cat"]);
    let mut state = with_saved(&built, &["Ant", "Cat"]);
    cut_and_land(&mut state);
    cut_and_land(&mut state);
    assert_eq!(listed(&state), ["Ant", "Cat"]);

    let undone = state.update(Action::Undo);
    let taken = state.update(Action::Pile(Box::new(remove_cards::Action::Taken {
        ticket: pile_ticket(&undone),
        taken: None,
    })));
    let row = (built.entries.iter())
        .find(|e| e.card.scryfall_data.name == "Cat")
        .map(|e| e.deck_card.clone());
    drop(
        state.update(Action::Pile(Box::new(remove_cards::Action::Restored {
            ticket: pile_ticket(&taken),
            deck_card: Box::new(row.expect("Cat was in the deck")),
        }))),
    );
    assert_eq!(top(&state).as_deref(), Some("Cat"), "the cut card is back");
    assert_eq!(listed(&state), ["Ant"], "the count and the list agree");
    drop(state.update(Action::Keep));
    assert_eq!(state.view(), View::End { cut: 1 });
    assert_eq!(listed(&state), ["Ant"]);
}

#[test]
fn nothing_cut_has_no_list() {
    let built = deck_of(&["Ant", "Bat"]);
    let mut state = with_saved(&built, &["Ant"]);
    drop(state.update(Action::Keep));
    assert_eq!(state.view(), View::End { cut: 0 });
    assert_eq!(state.cut_rows(), Vec::new());
    assert_eq!(cut_count(0), NOTHING_CUT);
    assert_eq!(cut_count(1), "1 cut");
}

#[test]
fn a_card_cut_on_an_earlier_visit_is_fetched_once_and_listed_first() {
    let then = deck_of(&["Ant", "Bat", "Cat"]);
    let now = without(&then, &["Ant"]);
    let ant = id_of(&then, "Ant");
    let (mut state, ticket) = opened(&now);
    let asked = state.update(Action::Asked {
        ticket,
        reply: Box::new(HttpTuneCuts::Cuts {
            run_id: Uuid::from_u128(7),
            cuts: vec![cut(&then, "Ant"), cut(&then, "Bat")],
            runs_left: 2,
            fresh: false,
        }),
    });
    assert_eq!(
        fetched(&asked),
        Vec::<Uuid>::new(),
        "not before the end shows"
    );

    let last = state.update(Action::Cut);
    assert_eq!(state.view(), View::End { cut: 2 });
    assert_eq!(fetched(&last), [ant], "the card this visit never held");
    assert_eq!(listed(&state), ["?", "Bat"], "a ghost row until it lands");
    assert_eq!(state.cut_rows().first().map(CutRow::id), Some(ant));

    let again = state.update(Action::More);
    assert_eq!(fetched(&again), Vec::<Uuid>::new(), "asked for once");

    let card = then.entries.iter().find(|e| e.card.scryfall_data.id == ant);
    let card = card.map(|e| e.card.clone()).expect("Ant");
    assert_eq!(state.update(Action::Fetched(Box::new(card))), Vec::new());
    assert_eq!(listed(&state), ["Ant", "Bat"]);
}

#[test]
fn a_cut_put_back_while_away_is_not_listed() {
    let then = deck_of(&["Ant", "Bat", "Cat", "Dog"]);
    let names = ["Ant", "Bat", "Cat"];
    let mut state = with_saved(&then, &names);
    cut_and_land(&mut state);
    cut_and_land(&mut state);
    // Ant is put back on the deck page while Bat stays cut; the swipe that cut Bat comes back
    // with the place, and its card with it.
    let mut back = back_in(&state, &then, &without(&then, &["Bat"]), &names);
    drop(keep_the_rest(&mut back));
    assert_eq!(back.view(), View::End { cut: 1 });
    assert_eq!(listed(&back), ["Bat"], "only the card still cut");
}

#[test]
fn open_slots_show_only_for_a_deck_under_its_formats_size() {
    use zwipe_core::domain::deck::Format;

    let mut built = deck_of(&["Ant", "Bat", "Cat"]);
    let state = with_saved(&built, &["Ant"]);
    assert_eq!(state.open_slots(), None, "no format, no fixed size");

    built.deck_profile.format = Some(Format::Commander);
    let mut state = with_saved(&built, &["Ant"]);
    assert_eq!(state.open_slots(), Some(97));
    drop(state.update(Action::Cut));
    assert_eq!(state.open_slots(), Some(98), "the cut card's slot is open");
    assert_eq!(open_slots(98), "98 open slots");
    assert_eq!(open_slots(1), "1 open slot");

    built.deck_profile.format = Some(Format::Standard);
    assert_eq!(with_saved(&built, &["Ant"]).open_slots(), None);
}

#[test]
fn the_popup_lists_only_the_kinds_with_a_screen() {
    assert_eq!(Kind::BUILT, [Kind::Cuts, Kind::Adds]);
    assert!(Kind::Cuts.is_built());
    assert!(Kind::Adds.is_built());
    let labels = [Kind::Cuts, Kind::Adds].map(Kind::label);
    assert_eq!(labels, ["Cuts", "Adds"]);
}

#[test]
fn a_failed_run_keeps_its_cuts_usable_then_offers_retry() {
    let built = deck_of(&["Ant", "Bat"]);
    let (mut state, ticket) = opened(&built);
    let effects = state.update(Action::Asked {
        ticket,
        reply: Box::new(HttpTuneCuts::Running {
            run_id: Uuid::from_u128(9),
            runs_left: 2,
        }),
    });
    drop(state.update(Action::Read {
        ticket: run_ticket(&effects),
        run: Box::new(reading(
            TuneRunState::Failed,
            TuneStage::Checking,
            vec![cut(&built, "Ant")],
        )),
    }));
    assert_eq!(top(&state).as_deref(), Some("Ant"));
    assert!(!state.running());
    drop(state.update(Action::Keep));
    assert_eq!(state.view(), View::Failed);

    let retried = state.update(Action::Retry);
    assert!(
        !retried.iter().any(|e| matches!(e, Effect::AskCuts { .. })),
        "Retry fetches the deck first: {retried:?}"
    );
    assert_eq!(state.view(), View::Waiting);
    assert_eq!(state.steps(), None);
    let loaded = load(&mut state, &retried, &without(&built, &["Ant"]));
    assert!(
        matches!(loaded.as_slice(), [Effect::AskCuts { .. }]),
        "then asks again: {loaded:?}"
    );
}

#[test]
fn a_deck_that_cannot_load_asks_for_no_run_until_retry_brings_it_in() {
    let built = deck_of(&["Ant", "Bat"]);
    let mut state = State::new();
    let opened = state.update(Action::Open {
        deck_id: built.deck_profile.id,
        parked: None,
    });
    let failed = fail_load(&mut state, &opened);
    assert_eq!(state.view(), View::DeckFailed);
    assert_eq!(state.steps(), None, "no bar over a deck that failed");
    assert_eq!(state.run_id(), None);

    let retried = state.update(Action::Retry);
    let failed_again = fail_load(&mut state, &retried);
    assert_eq!(state.view(), View::DeckFailed);
    let asked_of_tune = |effects: &&Effect| match effects {
        Effect::AskCuts { .. }
        | Effect::ReadRun { .. }
        | Effect::Record { .. }
        | Effect::Rate { .. } => true,
        Effect::FetchCard { .. } | Effect::Pile(_) => false,
    };
    let early: Vec<&Effect> = [&opened, &failed, &retried, &failed_again]
        .into_iter()
        .flatten()
        .filter(asked_of_tune)
        .collect();
    assert_eq!(early, Vec::<&Effect>::new(), "nothing is asked of Tune");

    let retried = state.update(Action::Retry);
    let loaded = load(&mut state, &retried, &built);
    assert!(
        matches!(loaded.as_slice(), [Effect::AskCuts { .. }]),
        "the deck coming in asks for the cuts once: {loaded:?}"
    );
    assert_eq!(state.view(), View::Waiting);
    assert_eq!(state.update(Action::Keep), Vec::new(), "and only once");
}

#[test]
fn a_parked_run_is_not_read_while_its_deck_cannot_load() {
    let built = deck_of(&["Ant", "Bat"]);
    let mut state = State::new();
    let opened = state.update(Action::Open {
        deck_id: built.deck_profile.id,
        parked: Some(Parked {
            run_id: Uuid::from_u128(9),
            shown: Vec::new(),
            decided: 0,
            pile: None,
        }),
    });
    let failed = fail_load(&mut state, &opened);
    assert!(
        !(opened.iter().chain(&failed)).any(|e| matches!(e, Effect::ReadRun { .. })),
        "the run isn't read yet: {opened:?} {failed:?}"
    );
    assert_eq!(state.view(), View::DeckFailed);
    assert_eq!(state.steps(), None);
    assert!(
        state.parked().is_some(),
        "leaving now keeps the run's place"
    );

    let retried = state.update(Action::Retry);
    let loaded = load(&mut state, &retried, &built);
    assert!(
        matches!(
            loaded.as_slice(),
            [Effect::ReadRun { run_id, wait: false, .. }] if *run_id == Uuid::from_u128(9)
        ),
        "the deck coming in reads the parked run: {loaded:?}"
    );
}

#[test]
fn a_failed_ask_offers_retry() {
    let built = deck_of(&["Ant"]);
    let (mut state, ticket) = opened(&built);
    assert_eq!(state.update(Action::AskFailed { ticket }), Vec::new());
    assert_eq!(state.view(), View::Failed);
}

/// Tells `state` that the reading its `effects` asked for failed, and returns what it does next.
fn fail_read(state: &mut State, effects: &[Effect], answered: bool) -> Vec<Effect> {
    state.update(Action::ReadFailed {
        ticket: run_ticket(effects),
        gone: false,
        answered,
    })
}

/// Tells `state` that the server has the run at work, and returns the first reading's effects.
fn set_running(state: &mut State, ticket: Ticket) -> Vec<Effect> {
    state.update(Action::Asked {
        ticket,
        reply: Box::new(HttpTuneCuts::Running {
            run_id: Uuid::from_u128(7),
            runs_left: 2,
        }),
    })
}

#[test]
fn a_run_that_cannot_be_read_says_so_and_a_lost_connection_does_not() {
    for (answered, view) in [(true, View::Failed), (false, View::Waiting)] {
        let (mut state, ticket) = opened(&deck_of(&["Ant"]));
        let mut effects = set_running(&mut state, ticket);
        for failure in 1..=10 {
            assert_eq!(state.view(), View::Waiting, "before failure {failure}");
            effects = fail_read(&mut state, &effects, answered);
        }
        assert_eq!(state.view(), view, "answered {answered}");
        assert_eq!(effects.is_empty(), answered, "answered {answered}");
    }
}

#[test]
fn only_failures_in_a_row_end_the_wait_and_retry_counts_afresh() {
    let built = deck_of(&["Ant"]);
    let (mut state, ticket) = opened(&built);
    let mut effects = set_running(&mut state, ticket);
    for _ in 0..9 {
        effects = fail_read(&mut state, &effects, /* answered */ true);
    }
    effects = state.update(Action::Read {
        ticket: run_ticket(&effects),
        run: Box::new(reading(
            TuneRunState::Running,
            TuneStage::Reading,
            Vec::new(),
        )),
    });
    for _ in 0..9 {
        effects = fail_read(&mut state, &effects, /* answered */ true);
    }
    assert_eq!(
        state.view(),
        View::Waiting,
        "a good reading starts the count over"
    );
    drop(fail_read(&mut state, &effects, /* answered */ true));
    assert_eq!(state.view(), View::Failed);

    let effects = state.update(Action::Retry);
    let effects = load(&mut state, &effects, &built);
    let effects = set_running(&mut state, run_ticket(&effects));
    let effects = fail_read(&mut state, &effects, /* answered */ true);
    assert_eq!(state.view(), View::Waiting, "Retry starts the count over");
    assert!(!effects.is_empty(), "the run is read again");
}

#[test]
fn each_refusal_is_its_own_line() {
    let built = deck_of(&["Ant"]);
    for (reply, why) in [
        (HttpTuneCuts::NoRunsLeft, Stopped::NoRunsLeft),
        (HttpTuneCuts::Paused, Stopped::Paused),
        (HttpTuneCuts::Off, Stopped::Off),
    ] {
        let (mut state, ticket) = opened(&built);
        drop(state.update(Action::Asked {
            ticket,
            reply: Box::new(reply),
        }));
        assert_eq!(state.view(), View::Stopped(why));
        assert!(!state.running());
    }
    assert_eq!(Stopped::NoRunsLeft.line(), "No runs left today");
}

#[test]
fn a_finished_run_with_no_cuts_says_so() {
    let built = deck_of(&["Ant"]);
    let state = with_saved(&built, &[]);
    assert_eq!(state.view(), View::NoCuts);
    assert_eq!(state.count(), None);
}

#[test]
fn a_run_read_to_its_end_with_no_cuts_says_so_and_is_read_no_more() {
    let built = deck_of(&["Ant"]);
    let (mut state, ticket) = opened(&built);
    let effects = state.update(Action::Asked {
        ticket,
        reply: Box::new(HttpTuneCuts::Running {
            run_id: Uuid::from_u128(9),
            runs_left: 2,
        }),
    });
    let after = state.update(Action::Read {
        ticket: run_ticket(&effects),
        run: Box::new(reading(TuneRunState::Done, TuneStage::Picking, Vec::new())),
    });
    assert_eq!(after, Vec::new(), "a finished run is read no more");
    assert_eq!(state.view(), View::NoCuts);
    assert!(!state.running());
    assert_eq!(NO_CUTS, "Nothing to cut here");
    assert!(!NO_CUTS.contains(','), "no header carries a comma");
}

#[test]
fn a_cut_whose_card_left_the_deck_is_not_shown() {
    let built = deck_of(&["Ant", "Bat"]);
    let (mut state, ticket) = opened(&built);
    let gone = HttpTuneCut {
        scryfall_data_id: Uuid::from_u128(404),
        reason: "A card the deck no longer holds, named by an older answer.".to_owned(),
        charts: Vec::new(),
        rated: false,
        verdict: None,
    };
    drop(state.update(Action::Asked {
        ticket,
        reply: Box::new(HttpTuneCuts::Cuts {
            run_id: Uuid::from_u128(7),
            cuts: vec![gone, cut(&built, "Bat")],
            runs_left: 2,
            fresh: false,
        }),
    }));
    assert_eq!(top(&state).as_deref(), Some("Bat"));
    assert_eq!(state.count(), Some((1, 1)));
}

#[test]
fn a_parked_run_is_read_by_its_id_and_picks_up_after_the_decided_cuts() {
    let built = deck_of(&["Ant", "Bat", "Cat"]);
    let mut state = State::new();
    let effects = state.update(Action::Open {
        deck_id: built.deck_profile.id,
        parked: Some(Parked {
            run_id: Uuid::from_u128(9),
            shown: vec![id_of(&built, "Ant")],
            decided: 1,
            pile: None,
        }),
    });
    let loaded = load(&mut state, &effects, &built);
    assert!(
        !(effects.iter().chain(&loaded)).any(|e| matches!(e, Effect::AskCuts { .. })),
        "no second run is asked for: {effects:?} {loaded:?}"
    );
    drop(state.update(Action::Read {
        ticket: run_ticket(&loaded),
        run: Box::new(reading(
            TuneRunState::Done,
            TuneStage::Checking,
            vec![cut(&built, "Ant"), cut(&built, "Cat")],
        )),
    }));
    assert_eq!(top(&state).as_deref(), Some("Cat"));
    assert_eq!(state.count(), Some((2, 2)));
}

/// `built` without its cards `names`.
fn without(built: &Deck, names: &[&str]) -> Deck {
    let mut smaller = built.clone();
    smaller
        .entries
        .retain(|e| !names.contains(&e.card.scryfall_data.name.as_str()));
    smaller
}

/// A screen opened on `now` showing the saved answer `names`, whose cuts name `then`'s cards.
fn with_saved_from(then: &Deck, now: &Deck, names: &[&str]) -> State {
    let (mut state, ticket) = opened(now);
    drop(state.update(Action::Asked {
        ticket,
        reply: Box::new(HttpTuneCuts::Cuts {
            run_id: Uuid::from_u128(7),
            cuts: names.iter().map(|name| cut(then, name)).collect(),
            runs_left: 2,
            fresh: false,
        }),
    }));
    state
}

#[test]
fn a_saved_list_goes_on_with_the_cuts_whose_cards_are_still_in_the_deck() {
    let then = deck_of(&["Ant", "Bat", "Cat", "Dog"]);
    let now = without(&then, &["Ant"]);
    let mut state = with_saved_from(&then, &now, &["Ant", "Bat", "Cat"]);
    assert_eq!(top(&state).as_deref(), Some("Bat"), "Ant was cut before");
    assert_eq!(state.count(), Some((1, 2)));

    drop(state.update(Action::Keep));
    drop(state.update(Action::Keep));
    assert_eq!(
        state.view(),
        View::End { cut: 1 },
        "the cut made before this visit is counted"
    );
}

#[test]
fn a_saved_list_with_every_card_gone_shows_the_end() {
    let then = deck_of(&["Ant", "Bat", "Cat"]);
    let now = without(&then, &["Ant", "Bat"]);
    let state = with_saved_from(&then, &now, &["Ant", "Bat"]);
    assert_eq!(state.view(), View::End { cut: 2 });
    assert_eq!(state.count(), None);
    assert_eq!(state.parked(), None, "nothing is left to pick up");
}

/// `built` with its cards `names` moved to the maybeboard.
fn with_on_maybeboard(built: &Deck, names: &[&str]) -> Deck {
    let mut moved = built.clone();
    for entry in &mut moved.entries {
        if names.contains(&entry.card.scryfall_data.name.as_str()) {
            entry.deck_card.board = Board::Maybeboard;
        }
    }
    moved
}

#[test]
fn a_first_cut_moved_to_the_maybeboard_is_gone_and_the_list_goes_on() {
    let then = deck_of(&["Ant", "Bat", "Cat", "Dog", "Eel"]);
    let now = with_on_maybeboard(&then, &["Ant"]);
    let mut state = with_saved_from(&then, &now, &["Ant", "Bat", "Cat", "Dog"]);
    assert_eq!(
        top(&state).as_deref(),
        Some("Bat"),
        "Ant is off the main board"
    );
    assert_eq!(state.count(), Some((1, 3)));

    for (at, name) in [(2, "Cat"), (3, "Dog")] {
        drop(state.update(Action::Keep));
        assert_eq!(top(&state).as_deref(), Some(name));
        assert_eq!(state.count(), Some((at, 3)));
    }
    drop(state.update(Action::Keep));
    assert_eq!(
        state.view(),
        View::End { cut: 1 },
        "a card off the main board counts as one removed does"
    );
}

#[test]
fn a_middle_cut_moved_to_the_maybeboard_is_passed_over() {
    let then = deck_of(&["Ant", "Bat", "Cat", "Dog", "Eel"]);
    let now = with_on_maybeboard(&then, &["Bat"]);
    let mut state = with_saved_from(&then, &now, &["Ant", "Bat", "Cat", "Dog"]);
    let mut seen = Vec::new();
    while let Some(name) = top(&state) {
        seen.push((name, state.count()));
        drop(state.update(Action::Keep));
    }
    assert_eq!(
        seen,
        [
            ("Ant".to_owned(), Some((1, 3))),
            ("Cat".to_owned(), Some((2, 3))),
            ("Dog".to_owned(), Some((3, 3))),
        ]
    );
    assert_eq!(state.view(), View::End { cut: 1 });
}

#[test]
fn a_saved_list_with_every_card_on_the_maybeboard_shows_the_end() {
    let then = deck_of(&["Ant", "Bat", "Cat"]);
    let now = with_on_maybeboard(&then, &["Ant", "Bat"]);
    let state = with_saved_from(&then, &now, &["Ant", "Bat"]);
    assert_eq!(state.view(), View::End { cut: 2 });
    assert_eq!(state.count(), None);
    assert_eq!(state.parked(), None, "nothing is left to pick up");
}

#[test]
fn a_parked_run_brings_its_swipes_back_for_undo() {
    let built = deck_of(&["Ant", "Bat", "Cat", "Dog"]);
    let mut state = with_saved(&built, &["Ant", "Bat", "Cat"]);
    drop(state.update(Action::Cut));
    drop(state.update(Action::Keep));
    let parked = state.parked().expect("a cut is still undecided");
    assert_eq!(parked.decided, 2);
    assert_eq!(parked.pile.as_ref().map(|pile| pile.history.len()), Some(2));

    // Back in: the deck comes without the cut card, and the run is read again.
    let mut back = State::new();
    let effects = back.update(Action::Open {
        deck_id: built.deck_profile.id,
        parked: Some(parked.clone()),
    });
    assert_eq!(
        back.parked(),
        Some(parked),
        "leaving again before the deck is in keeps the place"
    );
    let loaded = load(&mut back, &effects, &without(&built, &["Ant"]));
    drop(back.update(Action::Read {
        ticket: run_ticket(&loaded),
        run: Box::new(reading(
            TuneRunState::Done,
            TuneStage::Checking,
            vec![cut(&built, "Ant"), cut(&built, "Bat"), cut(&built, "Cat")],
        )),
    }));
    assert_eq!(top(&back).as_deref(), Some("Cat"));
    assert_eq!(back.count(), Some((3, 3)));
    assert!(back.can_undo(), "the swipes came back with the pile");

    let keep_undone = back.update(Action::Undo);
    assert_eq!(
        recorded(&keep_undone),
        [(id_of(&built, "Bat"), TuneAction::Undo)]
    );
    assert_eq!(top(&back).as_deref(), Some("Bat"));

    let cut_undone = back.update(Action::Undo);
    assert_eq!(
        recorded(&cut_undone),
        [(id_of(&built, "Ant"), TuneAction::Undo)]
    );
    assert!(
        cut_undone.iter().any(|e| matches!(
            e,
            Effect::Pile(remove_cards::Effect::TakeUndo {
                claim: remove_cards::UndoClaim::Removed { card_id },
                ..
            }) if *card_id == id_of(&built, "Ant")
        )),
        "the cut's undo log entry is asked for, as Remove's is: {cut_undone:?}"
    );
    assert!(!back.can_undo());
}

/// The screen `state` left and opened again on the deck as it is `now`, the run read again as
/// done with the cuts `names` of `then`. No second run is asked for.
fn back_in(state: &State, then: &Deck, now: &Deck, names: &[&str]) -> State {
    let parked = state.parked().expect("a cut is still undecided");
    let mut back = State::new();
    let effects = back.update(Action::Open {
        deck_id: then.deck_profile.id,
        parked: Some(parked),
    });
    let loaded = load(&mut back, &effects, now);
    assert!(
        !(effects.iter().chain(&loaded)).any(|e| matches!(e, Effect::AskCuts { .. })),
        "no second run is asked for: {effects:?} {loaded:?}"
    );
    drop(back.update(Action::Read {
        ticket: run_ticket(&loaded),
        run: Box::new(reading(
            TuneRunState::Done,
            TuneStage::Checking,
            names.iter().map(|name| cut(then, name)).collect(),
        )),
    }));
    back
}

/// Keeps every cut left and returns each card's name with the count it showed under.
fn keep_the_rest(state: &mut State) -> Vec<(String, Option<(usize, usize)>)> {
    let mut seen = Vec::new();
    while let Some(name) = top(state) {
        seen.push((name, state.count()));
        drop(state.update(Action::Keep));
    }
    seen
}

#[test]
fn a_parked_first_cut_moved_to_the_maybeboard_is_dropped_on_the_way_back() {
    let then = deck_of(&["Ant", "Bat", "Cat", "Dog", "Eel"]);
    let names = ["Ant", "Bat", "Cat", "Dog"];
    let state = with_saved(&then, &names);
    let now = with_on_maybeboard(&then, &["Ant"]);
    let mut back = back_in(&state, &then, &now, &names);
    assert_eq!(
        keep_the_rest(&mut back),
        [
            ("Bat".to_owned(), Some((1, 3))),
            ("Cat".to_owned(), Some((2, 3))),
            ("Dog".to_owned(), Some((3, 3))),
        ],
        "Ant left the main board while the run was parked"
    );
    assert_eq!(back.view(), View::End { cut: 1 });
}

#[test]
fn a_parked_first_cut_deleted_is_dropped_on_the_way_back() {
    let then = deck_of(&["Ant", "Bat", "Cat", "Dog", "Eel"]);
    let names = ["Ant", "Bat", "Cat", "Dog"];
    let state = with_saved(&then, &names);
    let mut back = back_in(&state, &then, &without(&then, &["Ant"]), &names);
    assert_eq!(
        keep_the_rest(&mut back),
        [
            ("Bat".to_owned(), Some((1, 3))),
            ("Cat".to_owned(), Some((2, 3))),
            ("Dog".to_owned(), Some((3, 3))),
        ]
    );
    assert_eq!(back.view(), View::End { cut: 1 });
}

/// Ant kept, then the leave; Cat goes while away. The list goes on past Cat and the keep still
/// undoes.
#[test]
fn a_parked_middle_cut_gone_is_passed_over_and_the_swipes_stay() {
    let then = deck_of(&["Ant", "Bat", "Cat", "Dog", "Eel"]);
    let names = ["Ant", "Bat", "Cat", "Dog"];
    let mut state = with_saved(&then, &names);
    drop(state.update(Action::Keep));
    let mut back = back_in(&state, &then, &without(&then, &["Cat"]), &names);
    assert_eq!(top(&back).as_deref(), Some("Bat"));
    assert_eq!(back.count(), Some((2, 3)));
    drop(back.update(Action::Keep));
    assert_eq!(top(&back).as_deref(), Some("Dog"), "Cat is passed over");
    assert_eq!(back.count(), Some((3, 3)));

    drop(back.update(Action::Undo));
    let undone = back.update(Action::Undo);
    assert_eq!(
        recorded(&undone),
        [(id_of(&then, "Ant"), TuneAction::Undo)],
        "the keep made before the leave is undone"
    );
    assert_eq!(top(&back).as_deref(), Some("Ant"));
    assert_eq!(back.count(), Some((1, 3)));
    assert!(!back.can_undo());
}

#[test]
fn a_parked_list_with_every_card_gone_shows_the_end() {
    let then = deck_of(&["Ant", "Bat", "Cat"]);
    let names = ["Ant", "Bat"];
    let state = with_saved(&then, &names);
    let now = with_on_maybeboard(&without(&then, &["Ant"]), &["Bat"]);
    let back = back_in(&state, &then, &now, &names);
    assert_eq!(back.view(), View::End { cut: 2 });
    assert_eq!(back.count(), None);
    assert_eq!(back.parked(), None, "nothing is left to pick up");
}

/// Ant cut, then the leave; Bat goes while away. Undoing the cut brings Ant back to the head of
/// a list that no longer holds Bat.
#[test]
fn a_cut_undone_after_another_card_went_returns_to_the_shorter_list() {
    let then = deck_of(&["Ant", "Bat", "Cat", "Dog"]);
    let names = ["Ant", "Bat", "Cat"];
    let mut state = with_saved(&then, &names);
    drop(state.update(Action::Cut));
    let now = with_on_maybeboard(&without(&then, &["Ant"]), &["Bat"]);
    let mut back = back_in(&state, &then, &now, &names);
    assert_eq!(top(&back).as_deref(), Some("Cat"));
    assert_eq!(back.count(), Some((2, 2)));

    let undone = back.update(Action::Undo);
    assert_eq!(recorded(&undone), [(id_of(&then, "Ant"), TuneAction::Undo)]);
    let taken = back.update(Action::Pile(Box::new(remove_cards::Action::Taken {
        ticket: pile_ticket(&undone),
        taken: None,
    })));
    let restore = taken.iter().find_map(|e| match e {
        Effect::Pile(remove_cards::Effect::RestoreDeckCard { ticket, .. }) => Some(*ticket),
        Effect::Pile(_)
        | Effect::AskCuts { .. }
        | Effect::ReadRun { .. }
        | Effect::FetchCard { .. }
        | Effect::Record { .. }
        | Effect::Rate { .. } => None,
    });
    let row = (then.entries.iter())
        .find(|e| e.card.scryfall_data.name == "Ant")
        .map(|e| e.deck_card.clone());
    drop(
        back.update(Action::Pile(Box::new(remove_cards::Action::Restored {
            ticket: restore.expect("the undo puts the card back"),
            deck_card: Box::new(row.expect("Ant was in the deck")),
        }))),
    );
    assert_eq!(top(&back).as_deref(), Some("Ant"), "the cut card is back");
    assert_eq!(back.count(), Some((1, 2)));
    assert_eq!(
        keep_the_rest(&mut back),
        [
            ("Ant".to_owned(), Some((1, 2))),
            ("Cat".to_owned(), Some((2, 2))),
        ]
    );
    assert_eq!(back.view(), View::End { cut: 1 }, "only Bat is gone");
}

/// Ant and Bat kept, then the leave; Bat goes while away. Bat's keep goes with it, so the one
/// Undo left takes back Ant's.
#[test]
fn a_kept_card_gone_takes_its_keep_with_it() {
    let then = deck_of(&["Ant", "Bat", "Cat", "Dog"]);
    let names = ["Ant", "Bat", "Cat"];
    let mut state = with_saved(&then, &names);
    drop(state.update(Action::Keep));
    drop(state.update(Action::Keep));
    let mut back = back_in(&state, &then, &without(&then, &["Bat"]), &names);
    assert_eq!(top(&back).as_deref(), Some("Cat"));
    assert_eq!(back.count(), Some((2, 2)));

    let undone = back.update(Action::Undo);
    assert_eq!(recorded(&undone), [(id_of(&then, "Ant"), TuneAction::Undo)]);
    assert_eq!(top(&back).as_deref(), Some("Ant"));
    assert_eq!(back.count(), Some((1, 2)));
    assert!(!back.can_undo(), "Bat's keep went with Bat");
}

/// A screen that cut Ant and was left before the delete landed, back in on a deck read that
/// still holds Ant, with the undo log entry the delete records once it lands.
fn back_in_before_the_cut_landed(then: &Deck, names: &[&str]) -> (State, Effect) {
    let mut state = with_saved(then, names);
    let cut = state.update(Action::Cut);
    let back = back_in(&state, then, then, names);
    let landed = state.update(Action::Pile(Box::new(remove_cards::Action::Landed {
        ticket: pile_ticket(&cut),
    })));
    let logged = landed
        .into_iter()
        .find(|e| matches!(e, Effect::Pile(remove_cards::Effect::RecordUndo { .. })))
        .unwrap_or_else(|| panic!("a landed cut records its undo entry"));
    (back, logged)
}

/// The cut stands though the deck read on the way back still holds the card: it is not dealt
/// again, the count goes on past it and the end counts it.
#[test]
fn a_cut_in_flight_at_the_leave_stands() {
    let then = deck_of(&["Ant", "Bat", "Cat", "Dog"]);
    let (mut back, _) = back_in_before_the_cut_landed(&then, &["Ant", "Bat", "Cat"]);
    assert!(back.can_undo());
    assert_eq!(
        keep_the_rest(&mut back),
        [
            ("Bat".to_owned(), Some((2, 3))),
            ("Cat".to_owned(), Some((3, 3))),
        ],
        "Ant is not dealt a second time"
    );
    assert_eq!(back.view(), View::End { cut: 1 });
}

/// Its undo puts the card back on top once, whether the undo log holds the cut's entry (the
/// delete landed) or not (it never did, and the deck's row is the card).
#[test]
fn a_cut_in_flight_at_the_leave_undoes_to_one_card_on_top() {
    let then = deck_of(&["Ant", "Bat", "Cat", "Dog"]);
    for landed in [true, false] {
        let (mut back, logged) = back_in_before_the_cut_landed(&then, &["Ant", "Bat", "Cat"]);
        let Effect::Pile(remove_cards::Effect::RecordUndo { action, .. }) = logged else {
            panic!("not an undo entry: {logged:?}");
        };
        let undone = back.update(Action::Undo);
        assert_eq!(recorded(&undone), [(id_of(&then, "Ant"), TuneAction::Undo)]);
        drop(
            back.update(Action::Pile(Box::new(remove_cards::Action::Taken {
                ticket: pile_ticket(&undone),
                taken: landed.then_some(action),
            }))),
        );
        assert_eq!(top(&back).as_deref(), Some("Ant"), "landed {landed}");
        assert_eq!(back.count(), Some((1, 3)), "landed {landed}");
        let names: Vec<&str> = (back.window().iter())
            .map(|c| c.scryfall_data.name.as_str())
            .collect();
        assert_eq!(names, ["Ant", "Bat", "Cat"], "landed {landed}");
    }
}

/// A keep has no write to wait for: it stands, the next cut is on top and Undo takes it back.
#[test]
fn a_keep_made_just_before_the_leave_stands_and_undoes() {
    let then = deck_of(&["Ant", "Bat", "Cat", "Dog"]);
    let names = ["Ant", "Bat", "Cat"];
    let mut state = with_saved(&then, &names);
    drop(state.update(Action::Keep));
    let mut back = back_in(&state, &then, &then, &names);
    assert_eq!(top(&back).as_deref(), Some("Bat"));
    assert_eq!(back.count(), Some((2, 3)));

    let undone = back.update(Action::Undo);
    assert_eq!(recorded(&undone), [(id_of(&then, "Ant"), TuneAction::Undo)]);
    assert_eq!(top(&back).as_deref(), Some("Ant"));
    assert_eq!(back.count(), Some((1, 3)));
}

#[test]
fn a_late_reply_changes_nothing() {
    let built = deck_of(&["Ant"]);
    let (mut state, ticket) = opened(&built);
    drop(state.update(Action::AskFailed { ticket }));
    let before = state.clone();
    let effects = state.update(Action::Asked {
        ticket,
        reply: Box::new(HttpTuneCuts::Off),
    });
    assert_eq!(effects, Vec::new());
    assert_eq!(state, before);
}

#[test]
fn the_copy_is_one_short_line_each() {
    assert_eq!(checking(2, 6), "Checking 2/6");
    assert_eq!(checking(7, 6), "Checking 6/6");
    assert_eq!(cut_count(3), "3 cut");
    assert_eq!(runs_left(2), "2 left today");
    assert_eq!(DID_NOT_FINISH, "Cuts didn't finish");
}

/// Cuts the card on top and lands its delete, as a cut made a moment before the leave has.
fn cut_and_land(state: &mut State) {
    let cut = state.update(Action::Cut);
    drop(
        state.update(Action::Pile(Box::new(remove_cards::Action::Landed {
            ticket: pile_ticket(&cut),
        }))),
    );
}

/// Ant cut and its delete landed, then the leave; the deck page puts Ant back. The cut is gone:
/// Ant is offered again first, nothing is left to undo and the end counts no cut.
#[test]
fn a_cut_put_back_while_away_is_offered_again_and_not_counted() {
    let then = deck_of(&["Ant", "Bat", "Cat", "Dog"]);
    let names = ["Ant", "Bat", "Cat"];
    let mut state = with_saved(&then, &names);
    cut_and_land(&mut state);
    let mut back = back_in(&state, &then, &then, &names);
    assert!(!back.can_undo(), "the cut that was put back has no undo");
    assert_eq!(
        keep_the_rest(&mut back),
        [
            ("Ant".to_owned(), Some((1, 3))),
            ("Bat".to_owned(), Some((2, 3))),
            ("Cat".to_owned(), Some((3, 3))),
        ]
    );
    assert_eq!(back.view(), View::End { cut: 0 });
}

/// Ant cut and Bat kept, then the leave; Ant is put back. Bat's keep stays for Undo and Ant
/// comes up next, after the decided Bat.
#[test]
fn a_cut_put_back_comes_after_the_swipes_that_stay() {
    let then = deck_of(&["Ant", "Bat", "Cat", "Dog"]);
    let names = ["Ant", "Bat", "Cat"];
    let mut state = with_saved(&then, &names);
    cut_and_land(&mut state);
    drop(state.update(Action::Keep));
    let mut back = back_in(&state, &then, &then, &names);
    assert_eq!(top(&back).as_deref(), Some("Ant"));
    assert_eq!(back.count(), Some((2, 3)));

    let undone = back.update(Action::Undo);
    assert_eq!(
        recorded(&undone),
        [(id_of(&then, "Bat"), TuneAction::Undo)],
        "the keep is the one swipe left"
    );
    assert!(!back.can_undo());
    assert_eq!(
        keep_the_rest(&mut back),
        [
            ("Bat".to_owned(), Some((1, 3))),
            ("Ant".to_owned(), Some((2, 3))),
            ("Cat".to_owned(), Some((3, 3))),
        ]
    );
    assert_eq!(back.view(), View::End { cut: 0 });
}

/// Ant and Bat cut, then the leave; only Ant is put back. Bat's cut stays, counted and undoable.
#[test]
fn one_of_two_cuts_put_back_leaves_the_other_cut() {
    let then = deck_of(&["Ant", "Bat", "Cat", "Dog"]);
    let names = ["Ant", "Bat", "Cat"];
    let mut state = with_saved(&then, &names);
    cut_and_land(&mut state);
    cut_and_land(&mut state);
    let mut back = back_in(&state, &then, &without(&then, &["Bat"]), &names);
    assert_eq!(top(&back).as_deref(), Some("Ant"));
    assert_eq!(back.count(), Some((2, 3)));
    assert!(back.can_undo(), "Bat's cut still undoes");
    assert_eq!(
        keep_the_rest(&mut back),
        [
            ("Ant".to_owned(), Some((2, 3))),
            ("Cat".to_owned(), Some((3, 3))),
        ]
    );
    assert_eq!(back.view(), View::End { cut: 1 });

    drop(back.update(Action::Undo));
    drop(back.update(Action::Undo));
    let undone = back.update(Action::Undo);
    assert_eq!(recorded(&undone), [(id_of(&then, "Bat"), TuneAction::Undo)]);
    assert!(!back.can_undo());
}

/// The last undecided cut is the one put back: the run is parked again and comes back to it.
#[test]
fn a_cut_put_back_keeps_the_place_through_a_second_leave() {
    let then = deck_of(&["Ant", "Bat", "Cat"]);
    let names = ["Ant", "Bat"];
    let mut state = with_saved(&then, &names);
    cut_and_land(&mut state);
    let back = back_in(&state, &then, &then, &names);
    let again = back_in(&back, &then, &then, &names);
    assert_eq!(top(&again).as_deref(), Some("Ant"));
    assert_eq!(again.count(), Some((1, 2)));
    assert!(!again.can_undo());
}

/// Fails the delete in `cut`, as the server does for a card the deck no longer holds, and
/// returns the fetch the pile reads the deck again with.
fn refuse_cut(state: &mut State, cut: &[Effect]) -> Vec<Effect> {
    state.update(Action::Pile(Box::new(remove_cards::Action::Failed {
        ticket: pile_ticket(cut),
    })))
}

/// Ant was cut elsewhere while this screen still showed it. Its cut here is refused, the deck
/// read again no longer holds Ant, and the list goes on with Bat, as Remove's pile does.
#[test]
fn a_refused_cut_of_a_card_already_gone_goes_on_with_the_next_cut() {
    let then = deck_of(&["Ant", "Bat", "Cat", "Dog"]);
    let mut state = with_saved(&then, &["Ant", "Bat", "Cat"]);
    let cut = state.update(Action::Cut);
    let refused = refuse_cut(&mut state, &cut);
    assert_eq!(top(&state).as_deref(), Some("Ant"), "back for another try");
    assert!(!state.can_undo(), "the cut that never happened has no undo");

    drop(load(&mut state, &refused, &without(&then, &["Ant"])));
    assert_eq!(top(&state).as_deref(), Some("Bat"));
    assert_eq!(state.count(), Some((1, 2)));
    assert!(!state.can_undo());
    assert_eq!(
        keep_the_rest(&mut state),
        [
            ("Bat".to_owned(), Some((1, 2))),
            ("Cat".to_owned(), Some((2, 2))),
        ]
    );
    assert_eq!(
        state.view(),
        View::End { cut: 1 },
        "Ant is gone, as a cut is"
    );
}

/// The same after an earlier swipe: the keep stays decided and undoable, and the refused cut's
/// card leaves the list from under it.
#[test]
fn a_refused_cut_after_a_keep_leaves_the_keep_standing() {
    let then = deck_of(&["Ant", "Bat", "Cat", "Dog"]);
    let mut state = with_saved(&then, &["Ant", "Bat", "Cat"]);
    drop(state.update(Action::Keep));
    let cut = state.update(Action::Cut);
    let refused = refuse_cut(&mut state, &cut);
    drop(load(&mut state, &refused, &without(&then, &["Bat"])));
    assert_eq!(top(&state).as_deref(), Some("Cat"));
    assert_eq!(state.count(), Some((2, 2)));

    let undone = state.update(Action::Undo);
    assert_eq!(recorded(&undone), [(id_of(&then, "Ant"), TuneAction::Undo)]);
    assert_eq!(top(&state).as_deref(), Some("Ant"));
    assert_eq!(state.count(), Some((1, 2)));
}

/// A cut that failed while the deck still holds the card puts it back on top for another try.
#[test]
fn a_failed_cut_of_a_card_still_in_the_deck_comes_back_on_top() {
    let then = deck_of(&["Ant", "Bat", "Cat", "Dog"]);
    let mut state = with_saved(&then, &["Ant", "Bat", "Cat"]);
    let cut = state.update(Action::Cut);
    let refused = refuse_cut(&mut state, &cut);
    drop(load(&mut state, &refused, &then));
    assert_eq!(top(&state).as_deref(), Some("Ant"));
    assert_eq!(state.count(), Some((1, 3)));
}

/// The finished screen `state` left and opened again on the deck as it is `now`, the server
/// answering with `reply`.
fn reopened(state: &State, now: &Deck, reply: HttpTuneCuts) -> State {
    let left = state.left();
    assert!(
        matches!(left, Some(Left::End(_))),
        "a finished list with swipes is left behind: {left:?}"
    );
    let mut back = State::new();
    let effects = back.update(open(now.deck_profile.id, left));
    assert_eq!(
        back.left(),
        state.left(),
        "leaving again before the cuts are answered keeps the place"
    );
    let loaded = load(&mut back, &effects, now);
    assert!(
        matches!(loaded.as_slice(), [Effect::AskCuts { .. }]),
        "the cuts are asked for as on any visit: {loaded:?}"
    );
    drop(back.update(Action::Asked {
        ticket: run_ticket(&loaded),
        reply: Box::new(reply),
    }));
    back
}

/// The saved answer `names` of `built` under the run [`with_saved`] shows.
fn saved(built: &Deck, names: &[&str]) -> HttpTuneCuts {
    HttpTuneCuts::Cuts {
        run_id: Uuid::from_u128(7),
        cuts: names.iter().map(|name| cut(built, name)).collect(),
        runs_left: 2,
        fresh: false,
    }
}

/// Every cut decided, then the leave. Back in under the same run the end shows as it was left
/// and Undo takes the swipes back, newest first.
#[test]
fn a_finished_list_left_and_come_back_to_still_undoes() {
    let then = deck_of(&["Ant", "Bat", "Cat", "Dog"]);
    let names = ["Ant", "Bat", "Cat"];
    let mut state = with_saved(&then, &names);
    cut_and_land(&mut state);
    drop(state.update(Action::Keep));
    cut_and_land(&mut state);
    assert_eq!(state.view(), View::End { cut: 2 });
    assert_eq!(state.parked(), None, "no run is left to pick up");

    let now = without(&then, &["Ant", "Cat"]);
    let mut back = reopened(&state, &now, saved(&then, &names));
    assert_eq!(back.view(), View::End { cut: 2 });
    assert_eq!(back.count(), Some((3, 3)));
    assert!(back.can_undo(), "the swipes came back with the list");

    let cut_undone = back.update(Action::Undo);
    assert_eq!(
        recorded(&cut_undone),
        [(id_of(&then, "Cat"), TuneAction::Undo)]
    );
    assert!(
        cut_undone.iter().any(|e| matches!(
            e,
            Effect::Pile(remove_cards::Effect::TakeUndo {
                claim: remove_cards::UndoClaim::Removed { card_id },
                ..
            }) if *card_id == id_of(&then, "Cat")
        )),
        "the cut's undo log entry is asked for: {cut_undone:?}"
    );
    let keep_undone = back.update(Action::Undo);
    assert_eq!(
        recorded(&keep_undone),
        [(id_of(&then, "Bat"), TuneAction::Undo)]
    );
    assert_eq!(top(&back).as_deref(), Some("Bat"));
    assert_eq!(back.count(), Some((2, 3)));
    assert!(back.can_undo(), "Ant's cut is still to undo");
}

/// The deck changed while away, so the server starts a new run: the old list and its swipes go.
#[test]
fn a_finished_list_is_not_brought_back_under_another_run() {
    let then = deck_of(&["Ant", "Bat", "Cat", "Dog"]);
    let names = ["Ant", "Bat"];
    let mut state = with_saved(&then, &names);
    cut_and_land(&mut state);
    drop(state.update(Action::Keep));

    let now = without(&then, &["Ant", "Dog"]);
    let other = HttpTuneCuts::Cuts {
        run_id: Uuid::from_u128(8),
        cuts: vec![cut(&then, "Cat")],
        runs_left: 1,
        fresh: false,
    };
    let back = reopened(&state, &now, other);
    assert_eq!(top(&back).as_deref(), Some("Cat"));
    assert_eq!(back.count(), Some((1, 1)));
    assert!(!back.can_undo());
    assert_eq!(back.run_id(), Some(Uuid::from_u128(8)));

    let running = HttpTuneCuts::Running {
        run_id: Uuid::from_u128(9),
        runs_left: 1,
    };
    let back = reopened(&state, &now, running);
    assert_eq!(back.view(), View::Waiting);
    assert!(!back.can_undo());
    assert_eq!(
        back.left().map(|left| matches!(left, Left::Run(_))),
        Some(true)
    );
}

/// The last cut put back in the deck while away is offered again on the way back to the end.
#[test]
fn a_finished_list_offers_a_cut_put_back_while_away() {
    let then = deck_of(&["Ant", "Bat", "Cat"]);
    let names = ["Ant", "Bat"];
    let mut state = with_saved(&then, &names);
    cut_and_land(&mut state);
    cut_and_land(&mut state);
    let now = without(&then, &["Ant"]);
    let mut back = reopened(&state, &now, saved(&then, &names));
    assert_eq!(top(&back).as_deref(), Some("Bat"));
    assert_eq!(back.count(), Some((2, 2)));
    drop(back.update(Action::Keep));
    assert_eq!(back.view(), View::End { cut: 1 });
}

/// A finished list nobody swiped on leaves nothing behind, and neither does one mid-list.
#[test]
fn only_a_finished_list_with_swipes_is_left_as_ended() {
    let then = deck_of(&["Ant", "Bat", "Cat"]);
    let gone = with_saved_from(&then, &without(&then, &["Ant"]), &["Ant"]);
    assert_eq!(gone.view(), View::End { cut: 1 });
    assert_eq!(gone.left(), None);

    let mut state = with_saved(&then, &["Ant", "Bat"]);
    drop(state.update(Action::Keep));
    assert_eq!(state.ended(), None);
    assert!(matches!(state.left(), Some(Left::Run(_))));
    drop(state.update(Action::Undo));
    drop(state.update(Action::Keep));
    drop(state.update(Action::Keep));
    assert!(matches!(state.left(), Some(Left::End(_))));
}

/// Tune on, with `runs_left` of three runs a day.
fn status(runs_left: u32) -> HttpTuneStatus {
    HttpTuneStatus {
        enabled: true,
        runs_left,
        paused: false,
        down: false,
        runs_used: 3_u32.saturating_sub(runs_left),
        wanted_more: false,
        needs_verified_email: false,
    }
}

fn afternoon() -> Reset {
    Reset {
        same_day: true,
        time: "4:00 PM".to_owned(),
    }
}

#[test]
fn a_provider_that_is_down_is_its_own_stop_with_the_runs_kept() {
    let built = deck_of(&["Ant"]);
    let (mut state, ticket) = opened(&built);
    drop(state.update(Action::Asked {
        ticket,
        reply: Box::new(HttpTuneCuts::Down),
    }));
    assert_eq!(state.view(), View::Stopped(Stopped::Down));
    assert!(!state.running());
    assert_eq!(Stopped::Down.line(), "Workshop is down right now");
    assert_eq!(
        Stopped::Down.note(None).as_deref(),
        Some("Your runs are kept")
    );
    assert_eq!(state.parked(), None, "nothing to come back to");
}

#[test]
fn a_run_the_provider_turned_away_ends_on_down_and_any_other_failure_on_retry() {
    let built = deck_of(&["Ant"]);
    let failed = |failure: Option<TuneFailure>| {
        let (mut state, ticket) = opened(&built);
        let effects = state.update(Action::Asked {
            ticket,
            reply: Box::new(HttpTuneCuts::Running {
                run_id: Uuid::from_u128(7),
                runs_left: 3,
            }),
        });
        let after = state.update(Action::Read {
            ticket: run_ticket(&effects),
            run: Box::new(HttpTuneRun {
                failure,
                ..reading(TuneRunState::Failed, TuneStage::Picking, Vec::new())
            }),
        });
        assert_eq!(after, Vec::new(), "a failed run is read no more");
        state
    };
    let mut down = failed(Some(TuneFailure::ProviderDown));
    assert_eq!(down.view(), View::Down);
    assert!(!down.running());
    assert_eq!(failed(None).view(), View::Failed);

    // Asking again starts clean: a run that then fails some other way offers Retry.
    let retried = down.update(Action::Retry);
    assert!(
        !retried.is_empty(),
        "the deck is fetched again: {retried:?}"
    );
    assert_eq!(down.view(), View::Waiting);
}

#[test]
fn the_popup_counts_the_runs_on_the_die_while_runs_can_start() {
    let popup = Popup::new(&status(2), Some(&afternoon()), false);
    assert_eq!(
        popup,
        Popup {
            stopped: None,
            runs: Some(2),
            line: "left today",
            sub: None,
            want_more: None,
        }
    );
    assert_eq!(popup.spoken(), "2 left today");
}

#[test]
fn the_popup_with_the_days_runs_used_blanks_the_die_says_when_and_offers_want_more() {
    let spent = status(0);
    let waiting = Popup::new(&spent, None, false);
    assert_eq!(waiting.stopped, Some(Stopped::NoRunsLeft));
    assert_eq!(waiting.runs, None, "the die is blank");
    assert_eq!(waiting.line, "No runs left today");
    assert_eq!(waiting.sub, None, "the device hasn't told the time yet");
    assert_eq!(waiting.want_more, Some(WantMore::Offered));
    assert_eq!(waiting.spoken(), "No runs left today");

    let told = Popup::new(&spent, Some(&afternoon()), false);
    assert_eq!(told.sub.as_deref(), Some("More at 4:00 PM"));
    let tomorrow = Reset {
        same_day: false,
        time: "9:00".to_owned(),
    };
    let told = Popup::new(&spent, Some(&tomorrow), false);
    assert_eq!(told.sub.as_deref(), Some("More tomorrow at 9:00"));

    // Pressed this visit, or on the server's word: noted for the day.
    assert_eq!(
        Popup::new(&spent, None, true).want_more,
        Some(WantMore::Noted)
    );
    let asked = HttpTuneStatus {
        wanted_more: true,
        ..spent
    };
    assert_eq!(
        Popup::new(&asked, None, false).want_more,
        Some(WantMore::Noted)
    );
}

#[test]
fn a_pause_and_a_provider_down_keep_the_runs_on_the_die_and_offer_nothing() {
    let paused = HttpTuneStatus {
        paused: true,
        ..status(2)
    };
    let popup = Popup::new(&paused, Some(&afternoon()), false);
    assert_eq!(
        (popup.stopped, popup.runs, popup.line, popup.sub.as_deref()),
        (
            Some(Stopped::Paused),
            Some(2),
            "Workshop is paused for now",
            Some("Back next month")
        )
    );
    assert_eq!(popup.want_more, None);

    let down = HttpTuneStatus {
        down: true,
        ..status(2)
    };
    let popup = Popup::new(&down, None, false);
    assert_eq!(
        (popup.stopped, popup.runs, popup.line, popup.sub.as_deref()),
        (
            Some(Stopped::Down),
            Some(2),
            "Workshop is down right now",
            Some("Your runs are kept")
        )
    );
    assert_eq!(popup.want_more, None);

    // Down comes before a pause, and a pause before the account's own runs.
    let all = HttpTuneStatus {
        down: true,
        paused: true,
        ..status(0)
    };
    assert_eq!(Stopped::of(&all), Some(Stopped::Down));
    let paused_and_spent = HttpTuneStatus {
        paused: true,
        ..status(0)
    };
    let popup = Popup::new(&paused_and_spent, None, false);
    assert_eq!(popup.stopped, Some(Stopped::Paused));
    assert_eq!(popup.runs, None, "no runs, so the die is blank");
    assert_eq!(popup.want_more, None, "more runs wouldn't lift a pause");
    for stop in [
        Stopped::NoRunsLeft,
        Stopped::Paused,
        Stopped::Down,
        Stopped::Off,
    ] {
        assert!(
            !stop.line().contains(','),
            "{stop:?}: no header carries a comma"
        );
    }
}

#[test]
fn the_tune_help_opens_on_the_beta_and_the_accounts_own_runs_a_day() {
    let hint = tune_hint(status(1).runs_a_day(), None);
    let lines: Vec<String> = hint.blocks.iter().map(Block::plain).collect();
    assert_eq!(
        lines[0],
        "Workshop is in beta. You get 3 runs a day for now and that number can change."
    );
    assert!(
        matches!(&hint.blocks[0], Block::Line(spans) if matches!(
            spans.first(),
            Some(Span::Emph { text, role: Role::Primary }) if text == "Workshop is in beta."
        )),
        "the beta is the emphasis: {:?}",
        hint.blocks[0]
    );
    assert!(lines.iter().any(|line| line.contains("AI")), "{lines:?}");
    assert!(
        lines.iter().any(|line| line.contains("an AI provider")),
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|line| line.contains("saved answer") && line.contains("no run")),
        "{lines:?}"
    );
    for kind in ["Cuts picks", "Adds picks"] {
        assert!(
            lines.iter().any(|line| line.starts_with(kind)),
            "{kind}: {lines:?}"
        );
    }
    assert!(!lines.iter().any(|line| line.contains("come back")));
    assert!(!lines.join(" ").contains("trial"));

    let granted = tune_hint(20, Some(&afternoon()));
    let lines: Vec<String> = granted.blocks.iter().map(Block::plain).collect();
    assert!(lines[0].contains("You get 20 runs a day"), "{lines:?}");
    assert_eq!(lines.last().unwrap(), "Runs come back at 4:00 PM.");
    let one = tune_hint(1, None);
    assert!(one.blocks[0].plain().contains("You get 1 run a day"));
}

/// Whether the cut on top reads as rated.
fn top_is_rated(state: &State) -> bool {
    let view = state.view();
    let View::Card(cut) = view else {
        panic!("no card on top: {view:?}");
    };
    cut.rated
}

/// A thumbs down as the feedback block sends it.
fn thumbs_down() -> Sent {
    Sent {
        verdict: TuneVerdict::Down,
        reason: Some(TuneRatingReason::GoodInDeck),
        note: Some("Bat is how this deck wins".to_owned()),
    }
}

#[test]
fn a_rating_is_sent_for_the_card_on_top_and_the_cut_reads_as_rated_from_then_on() {
    let built = deck_of(&["Ant", "Bat", "Cat"]);
    let mut state = with_saved(&built, &["Bat", "Cat"]);
    assert!(!top_is_rated(&state));

    let effects = state.update(Action::Rate(thumbs_down()));
    assert_eq!(
        effects,
        [Effect::Rate {
            run_id: Uuid::from_u128(7),
            rating: HttpTuneRating {
                scryfall_data_id: id_of(&built, "Bat"),
                verdict: TuneVerdict::Down,
                reason: Some(TuneRatingReason::GoodInDeck),
                note: Some("Bat is how this deck wins".to_owned()),
            },
        }]
    );
    assert!(effects.iter().all(Effect::outlives_screen));
    assert!(top_is_rated(&state));

    drop(state.update(Action::Keep));
    assert_eq!(top(&state).as_deref(), Some("Cat"));
    assert!(!top_is_rated(&state), "the next cut has its own rating");
    drop(state.update(Action::Undo));
    assert!(
        top_is_rated(&state),
        "Bat is still rated when it comes back"
    );
}

#[test]
fn a_cut_the_server_says_is_rated_opens_rated_and_a_stale_reading_does_not_unrate_one() {
    let built = deck_of(&["Ant", "Bat", "Cat"]);
    let (mut state, ticket) = opened(&built);
    let rated = HttpTuneCut {
        rated: true,
        ..cut(&built, "Bat")
    };
    let effects = state.update(Action::Asked {
        ticket,
        reply: Box::new(HttpTuneCuts::Running {
            run_id: Uuid::from_u128(9),
            runs_left: 2,
        }),
    });
    let cuts = vec![rated, cut(&built, "Cat")];
    let running = reading(TuneRunState::Running, TuneStage::Checking, cuts);
    let effects = state.update(Action::Read {
        ticket: run_ticket(&effects),
        run: Box::new(running.clone()),
    });
    assert!(top_is_rated(&state), "rated on an earlier visit");

    drop(state.update(Action::Keep));
    assert_eq!(top(&state).as_deref(), Some("Cat"));
    assert!(!top_is_rated(&state));
    drop(state.update(Action::Rate(thumbs_down())));
    drop(state.update(Action::Read {
        ticket: run_ticket(&effects),
        run: Box::new(running),
    }));
    assert_eq!(top(&state).as_deref(), Some("Cat"));
    assert!(
        top_is_rated(&state),
        "a reading from before the rating landed leaves it rated"
    );
}

#[test]
fn a_rating_the_server_did_not_take_leaves_the_cut_unrated_and_can_be_sent_again() {
    let built = deck_of(&["Ant", "Bat", "Cat"]);
    let mut state = with_saved(&built, &["Bat", "Cat"]);
    let bat = id_of(&built, "Bat");
    assert_eq!(state.rating(), None);

    drop(state.update(Action::Rate(thumbs_down())));
    assert_eq!(
        state.rating(),
        Some(Attempt {
            number: 1,
            delivery: Delivery::Sending
        })
    );
    let effects = state.update(Action::Rated {
        card_id: bat,
        accepted: false,
    });
    assert_eq!(effects, Vec::new());
    assert_eq!(
        state.rating(),
        Some(Attempt {
            number: 1,
            delivery: Delivery::Failed
        })
    );
    assert!(!top_is_rated(&state), "nothing was stored");

    drop(state.update(Action::Rate(thumbs_down())));
    assert_eq!(
        state.rating(),
        Some(Attempt {
            number: 2,
            delivery: Delivery::Sending
        }),
        "a second try is news even when it ends as the first did"
    );
    drop(state.update(Action::Rated {
        card_id: bat,
        accepted: true,
    }));
    assert_eq!(
        state.rating(),
        Some(Attempt {
            number: 2,
            delivery: Delivery::Accepted
        })
    );
    assert!(top_is_rated(&state));

    // Rated once already, a later rating that fails leaves the stored one standing.
    drop(state.update(Action::Rate(thumbs_down())));
    drop(state.update(Action::Rated {
        card_id: bat,
        accepted: false,
    }));
    assert!(top_is_rated(&state), "the earlier rating is still stored");

    drop(state.update(Action::Keep));
    assert_eq!(top(&state).as_deref(), Some("Cat"));
    assert_eq!(
        state.rating(),
        None,
        "the next cut has no rating on its way"
    );
}

#[test]
fn an_answer_for_another_cut_or_a_second_answer_changes_nothing() {
    let built = deck_of(&["Ant", "Bat", "Cat"]);
    let mut state = with_saved(&built, &["Bat", "Cat"]);
    drop(state.update(Action::Rate(thumbs_down())));
    drop(state.update(Action::Rated {
        card_id: id_of(&built, "Cat"),
        accepted: false,
    }));
    assert!(top_is_rated(&state));
    drop(state.update(Action::Rated {
        card_id: id_of(&built, "Bat"),
        accepted: true,
    }));
    drop(state.update(Action::Rated {
        card_id: id_of(&built, "Bat"),
        accepted: false,
    }));
    assert!(top_is_rated(&state), "the first answer stands");
}

#[test]
fn a_rating_with_no_card_on_top_sends_nothing() {
    let built = deck_of(&["Ant", "Bat"]);
    let (mut state, _) = opened(&built);
    assert_eq!(state.update(Action::Rate(thumbs_down())), Vec::new());
}

/// Which way the cut on top reads as rated.
fn top_verdict(state: &State) -> Option<TuneVerdict> {
    let view = state.view();
    let View::Card(cut) = view else {
        panic!("no card on top: {view:?}");
    };
    cut.verdict
}

/// A thumbs up as the feedback block sends it.
fn thumbs_up() -> Sent {
    Sent {
        verdict: TuneVerdict::Up,
        reason: None,
        note: None,
    }
}

#[test]
fn a_rating_the_server_took_tells_which_way_it_went_and_one_on_its_way_does_not() {
    for (sent, verdict) in [
        (thumbs_up(), TuneVerdict::Up),
        (thumbs_down(), TuneVerdict::Down),
    ] {
        let built = deck_of(&["Ant", "Bat", "Cat"]);
        let mut state = with_saved(&built, &["Bat", "Cat"]);
        let bat = id_of(&built, "Bat");
        assert_eq!(top_verdict(&state), None, "{verdict:?}: nothing rated yet");

        drop(state.update(Action::Rate(sent)));
        assert_eq!(top_verdict(&state), None, "{verdict:?}: still on its way");

        drop(state.update(Action::Rated {
            card_id: bat,
            accepted: true,
        }));
        assert_eq!(top_verdict(&state), Some(verdict));
        assert!(top_is_rated(&state), "{verdict:?}");
    }
}

#[test]
fn a_cut_still_tells_its_rating_when_the_player_comes_back_to_it() {
    let built = deck_of(&["Ant", "Bat", "Cat"]);
    let mut state = with_saved(&built, &["Bat", "Cat"]);
    let bat = id_of(&built, "Bat");
    drop(state.update(Action::Rate(thumbs_down())));
    drop(state.update(Action::Rated {
        card_id: bat,
        accepted: true,
    }));

    drop(state.update(Action::Keep));
    assert_eq!(top(&state).as_deref(), Some("Cat"));
    assert_eq!(top_verdict(&state), None, "Cat was never rated");

    drop(state.update(Action::Undo));
    assert_eq!(top(&state).as_deref(), Some("Bat"));
    assert_eq!(top_verdict(&state), Some(TuneVerdict::Down));
}

#[test]
fn a_reply_lands_on_its_own_cut_after_a_newer_rating() {
    for accepted in [true, false] {
        let built = deck_of(&["Ant", "Bat", "Cat"]);
        let mut state = with_saved(&built, &["Bat", "Cat"]);
        drop(state.update(Action::Rate(thumbs_up())));
        drop(state.update(Action::Keep));
        drop(state.update(Action::Rate(thumbs_up())));
        let newest = state
            .rating()
            .map(|rating| (rating.number, rating.delivery));
        assert_eq!(newest, Some((2, Delivery::Sending)));

        drop(state.update(Action::Rated {
            card_id: id_of(&built, "Bat"),
            accepted,
        }));
        assert_eq!(
            state
                .rating()
                .map(|rating| (rating.number, rating.delivery)),
            newest,
            "accepted {accepted}: Cat's rating is still on its way"
        );

        drop(state.update(Action::Undo));
        assert_eq!(top(&state).as_deref(), Some("Bat"));
        let delivery = if accepted {
            Delivery::Accepted
        } else {
            Delivery::Failed
        };
        assert_eq!(
            state
                .rating()
                .map(|rating| (rating.number, rating.delivery)),
            Some((1, delivery))
        );
        assert_eq!(top_is_rated(&state), accepted);
        assert_eq!(top_verdict(&state), accepted.then_some(TuneVerdict::Up));
    }
}

#[test]
fn a_saved_run_tells_which_way_each_cut_was_rated_and_a_newer_rating_takes_its_place() {
    let built = deck_of(&["Ant", "Bat", "Cat"]);
    let (mut state, ticket) = opened(&built);
    let bat = id_of(&built, "Bat");
    let rated = HttpTuneCut {
        rated: true,
        verdict: Some(TuneVerdict::Down),
        ..cut(&built, "Bat")
    };
    drop(state.update(Action::Asked {
        ticket,
        reply: Box::new(HttpTuneCuts::Cuts {
            run_id: Uuid::from_u128(7),
            cuts: vec![rated, cut(&built, "Cat")],
            runs_left: 2,
            fresh: false,
        }),
    }));
    assert_eq!(
        top_verdict(&state),
        Some(TuneVerdict::Down),
        "rated on an earlier visit"
    );

    drop(state.update(Action::Rate(thumbs_up())));
    assert_eq!(
        top_verdict(&state),
        Some(TuneVerdict::Down),
        "the old rating stands until the server has the new one"
    );
    drop(state.update(Action::Rated {
        card_id: bat,
        accepted: true,
    }));
    assert_eq!(top_verdict(&state), Some(TuneVerdict::Up));
}

#[test]
fn a_rating_the_server_refused_is_not_told_as_given() {
    let built = deck_of(&["Ant", "Bat", "Cat"]);
    let mut state = with_saved(&built, &["Bat", "Cat"]);
    let bat = id_of(&built, "Bat");
    drop(state.update(Action::Rate(thumbs_down())));
    drop(state.update(Action::Rated {
        card_id: bat,
        accepted: false,
    }));
    assert_eq!(top_verdict(&state), None);
    assert!(!top_is_rated(&state));

    drop(state.update(Action::Rate(thumbs_up())));
    drop(state.update(Action::Rated {
        card_id: bat,
        accepted: true,
    }));
    drop(state.update(Action::Rate(thumbs_down())));
    drop(state.update(Action::Rated {
        card_id: bat,
        accepted: false,
    }));
    assert_eq!(
        top_verdict(&state),
        Some(TuneVerdict::Up),
        "a refused change leaves the rating the server has"
    );
}

#[test]
fn a_thumbs_down_on_a_cut_offers_good_in_this_deck_and_on_an_add_bad_in_this_deck() {
    use crate::screens::tune_run::List;

    let labels = |list| feedback::reasons(list).map(feedback::reason_label);
    assert_eq!(
        labels(List::Cuts),
        [
            "Wrong about the card",
            "Good in this deck",
            "Reason unclear"
        ],
        "Cuts"
    );
    assert_eq!(
        labels(List::Adds),
        ["Wrong about the card", "Bad in this deck", "Reason unclear"],
        "Adds"
    );
    assert!(
        !feedback::reasons(List::Adds).contains(&TuneRatingReason::GoodInDeck),
        "an add is never offered praise as what was wrong"
    );
}

/// A deck of Alpha at `copies`, Bravo at two and Cloud at one, with a saved run that cuts all
/// three.
fn with_copies(copies: i32) -> (Deck, State) {
    let mut built = deck_of(&["Alpha", "Bravo", "Cloud"]);
    for (entry, held) in built.entries.iter_mut().zip([copies, 2, 1]) {
        entry.deck_card.quantity = Quantity::new(held).unwrap();
    }
    let state = with_saved(&built, &["Alpha", "Bravo", "Cloud"]);
    (built, state)
}

fn copies_of(state: &State, built: &Deck, name: &str) -> i32 {
    state.copies_held(id_of(built, name))
}

/// The count writes waiting to be sent, each with its ticket and copies.
fn counts(state: &mut State) -> Vec<(Ticket, i32)> {
    let writes = state.take_copy_writes().into_iter();
    writes.map(|write| (write.ticket, write.quantity)).collect()
}

/// Cuts the card on top and hands back its one count write.
fn cut_one(state: &mut State) -> (Ticket, i32) {
    let effects = state.update(Action::Cut);
    assert_eq!(deletes(&effects), 0);
    let sent = counts(state);
    assert_eq!(sent.len(), 1);
    sent[0]
}

fn deletes(effects: &[Effect]) -> usize {
    let is_delete = |effect: &&Effect| {
        matches!(
            effect,
            Effect::Pile(remove_cards::Effect::DeleteDeckCard { .. })
        )
    };
    effects.iter().filter(is_delete).count()
}

fn pile(state: &mut State, action: remove_cards::Action) -> Vec<Effect> {
    state.update(Action::Pile(Box::new(action)))
}

/// Lands the write holding `ticket` and hands back the undo log entry it records.
fn land(state: &mut State, ticket: Ticket) -> Option<UndoAction> {
    logged(&pile(state, remove_cards::Action::Landed { ticket }))
}

fn logged(effects: &[Effect]) -> Option<UndoAction> {
    effects.iter().find_map(|effect| {
        if let Effect::Pile(remove_cards::Effect::RecordUndo { action, .. }) = effect {
            Some(action.clone())
        } else {
            None
        }
    })
}

/// Undoes the newest cut once it has landed, its entry `taken` off the undo log, and hands back
/// the count write that puts the copy back.
fn undo_landed(state: &mut State, taken: Option<UndoAction>) -> (Ticket, i32) {
    let asked = state.update(Action::Undo);
    let claimed = asked.iter().find_map(|effect| {
        if let Effect::Pile(remove_cards::Effect::TakeUndo { ticket, claim, .. }) = effect {
            Some((*ticket, *claim))
        } else {
            None
        }
    });
    let (ticket, claim) = claimed.expect("a landed cut's undo claims its entry");
    assert!(taken.as_ref().is_some_and(|entry| claim.matches(entry)));
    let _ = pile(state, remove_cards::Action::Taken { ticket, taken });
    counts(state)[0]
}

#[test]
fn a_cut_takes_one_copy_and_its_undo_puts_that_copy_back() {
    let (built, mut state) = with_copies(3);
    let (ticket, sent) = cut_one(&mut state);
    assert_eq!(sent, 2);
    assert_eq!(copies_of(&state, &built, "Alpha"), 2);
    assert_eq!(top(&state).as_deref(), Some("Bravo"));
    let entry = land(&mut state, ticket);
    assert!(matches!(
        entry,
        Some(UndoAction::QuantityChanged {
            net: -1,
            baseline: 3,
            ..
        })
    ));
    let (ticket, sent) = undo_landed(&mut state, entry);
    assert_eq!(sent, 3);
    assert_eq!(land(&mut state, ticket), None);
    assert_eq!(copies_of(&state, &built, "Alpha"), 3);
    assert_eq!(top(&state).as_deref(), Some("Alpha"));
    assert_eq!(state.cut_rows(), []);
}

#[test]
fn a_refused_cut_leaves_every_copy_and_offers_the_card_again() {
    let (built, mut state) = with_copies(3);
    let (first, _) = cut_one(&mut state);
    let (second, _) = cut_one(&mut state);
    assert_eq!(top(&state).as_deref(), Some("Cloud"));
    let refused = pile(&mut state, remove_cards::Action::Failed { ticket: first });
    assert_eq!(copies_of(&state, &built, "Alpha"), 3);
    assert_eq!(copies_of(&state, &built, "Bravo"), 1);
    assert_eq!(top(&state).as_deref(), Some("Alpha"));
    let _ = land(&mut state, second);
    // The deck read again says the same.
    let mut server = built.clone();
    server.entries[1].deck_card.quantity = Quantity::one();
    let again = load(&mut state, &refused, &server);
    let _ = load(&mut state, &again, &server);
    assert_eq!(copies_of(&state, &built, "Alpha"), 3);
    assert_eq!(top(&state).as_deref(), Some("Alpha"));
    assert_eq!(cut_one(&mut state).1, 2);
    assert_eq!(top(&state).as_deref(), Some("Cloud"));
}

#[test]
fn a_refused_undo_leaves_the_cut_standing() {
    let (built, mut state) = with_copies(3);
    let (ticket, _) = cut_one(&mut state);
    let entry = land(&mut state, ticket);
    let (ticket, _) = undo_landed(&mut state, entry.clone());
    let refused = pile(&mut state, remove_cards::Action::Failed { ticket });
    assert_eq!(copies_of(&state, &built, "Alpha"), 2);
    assert_eq!(top(&state).as_deref(), Some("Bravo"));
    assert_eq!(logged(&refused), entry, "the entry is back on the log");
    assert_eq!(undo_landed(&mut state, entry).1, 3);
}

#[test]
fn cut_undo_and_cut_again_before_any_reply_ends_one_copy_down() {
    let (built, mut state) = with_copies(3);
    let mut sent = vec![cut_one(&mut state)];
    let _ = state.update(Action::Undo);
    sent.extend(counts(&mut state));
    assert_eq!(copies_of(&state, &built, "Alpha"), 3);
    assert_eq!(top(&state).as_deref(), Some("Alpha"));
    sent.push(cut_one(&mut state));
    let quantities: Vec<i32> = sent.iter().map(|(_, copies)| *copies).collect();
    assert_eq!(quantities, [2, 3, 2]);
    let landed = sent.iter().map(|(ticket, _)| land(&mut state, *ticket));
    let entries: Vec<UndoAction> = landed.flatten().collect();
    assert_eq!(entries.len(), 1, "only the cut that stands is logged");
    assert_eq!(copies_of(&state, &built, "Alpha"), 2);
    assert_eq!(top(&state).as_deref(), Some("Bravo"));
}

#[test]
fn the_last_copy_is_deleted_and_the_end_lists_one_copy_of_each_cut() {
    let (built, mut state) = with_copies(3);
    for _ in 0..2 {
        let (ticket, _) = cut_one(&mut state);
        let _ = land(&mut state, ticket);
    }
    let last = state.update(Action::Cut);
    assert_eq!(deletes(&last), 1);
    assert_eq!(counts(&mut state), []);
    assert_eq!(copies_of(&state, &built, "Cloud"), 0);
    assert_eq!(state.view(), View::End { cut: 3 });
    assert_eq!(listed(&state), ["Alpha", "Bravo", "Cloud"]);
    let one_each = |row: &CutRow| matches!(row, CutRow::Card { copies: 1, .. });
    assert!(state.cut_rows().iter().all(one_each));
}

#[test]
fn a_cut_of_one_copy_stands_after_a_leave_unless_the_copy_is_back() {
    let (built, mut state) = with_copies(3);
    let (ticket, _) = cut_one(&mut state);
    let _ = land(&mut state, ticket);
    let parked = state.parked().expect("cuts are left undecided");
    let mut lower = built.clone();
    lower.entries[0].deck_card.quantity = Quantity::new(2).unwrap();
    for (server, on_top, held) in [(&lower, "Bravo", 2), (&built, "Alpha", 3)] {
        let mut back = State::new();
        let opening = back.update(Action::Open {
            deck_id: built.deck_profile.id,
            parked: Some(parked.clone()),
        });
        let asked = load(&mut back, &opening, server);
        let cuts = ["Alpha", "Bravo", "Cloud"].map(|name| cut(&built, name));
        let run = reading(TuneRunState::Done, TuneStage::Checking, cuts.to_vec());
        let _ = back.update(Action::Read {
            ticket: run_ticket(&asked),
            run: Box::new(run),
        });
        assert_eq!(top(&back).as_deref(), Some(on_top));
        assert_eq!(copies_of(&back, &built, "Alpha"), held);
        assert_eq!(back.can_undo(), held == 2);
    }
}

#[test]
fn an_unverified_email_comes_before_every_other_stop_and_offers_no_want_more() {
    let unverified = HttpTuneStatus {
        needs_verified_email: true,
        runs_used: 0,
        ..status(0)
    };
    let every_stop = HttpTuneStatus {
        enabled: false,
        down: true,
        paused: true,
        wanted_more: true,
        ..unverified
    };
    for status in [unverified, every_stop] {
        let popup = Popup::new(&status, Some(&afternoon()), false);
        assert_eq!(
            popup,
            Popup {
                stopped: Some(Stopped::UnverifiedEmail),
                runs: None,
                line: "Verify your email in Account to use Workshop",
                sub: None,
                want_more: None,
            },
            "{status:?}"
        );
        assert_eq!(
            popup.spoken(),
            "Verify your email in Account to use Workshop"
        );
    }
}

#[test]
fn the_tune_help_leaves_out_the_runs_a_day_when_there_are_none() {
    let hint = tune_hint(0, Some(&afternoon()));
    let lines: Vec<String> = hint.blocks.iter().map(Block::plain).collect();
    assert_eq!(lines[0], "Workshop is in beta.");
    assert!(!lines.join(" ").contains("a day"), "{lines:?}");
}
