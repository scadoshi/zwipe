use chrono::Utc;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::deck::format::Format;
use zwipe_core::domain::deck::{Board, Deck, DeckCard, Quantity};
use zwipe_core::http::contracts::tune::{
    TuneChart, TuneRatingReason, TuneRunState, TuneStage, TuneVerdict,
};

use super::*;
use crate::screens::add_cards::Reversal;
use crate::stores::undo::UndoAction;
use crate::test_support::{card, deck, deck_profile};

/// The run every test reads.
const RUN: Uuid = Uuid::from_u128(7);

/// A Commander deck of `names`, one copy each on the main board: far from full.
fn deck_of(names: &[&str]) -> Deck {
    let mut profile = deck_profile("Grow");
    profile.format = Some(Format::Commander);
    deck(profile, names.iter().map(|name| card(name)).collect())
}

/// An Oathbreaker deck holding `count` cards, of the 60 its format plays.
fn oathbreaker_deck(count: usize) -> Deck {
    let mut profile = deck_profile("Brim");
    profile.format = Some(Format::Oathbreaker);
    let cards = (0..count).map(|n| card(&format!("Held {n}"))).collect();
    deck(profile, cards)
}

/// The cards named `names`, none of them in any deck.
fn cards(names: &[&str]) -> Vec<Card> {
    names.iter().map(|name| card(name)).collect()
}

/// The add of `card`.
fn add(card: &Card) -> HttpTuneCut {
    HttpTuneCut {
        scryfall_data_id: card.scryfall_data.id,
        reason: format!("{} fills a gap here.", card.scryfall_data.name),
        charts: vec![TuneChart::ManaCurve],
        rated: false,
        verdict: None,
    }
}

/// A reading of a run in state `ended` whose adds so far are of `suggested`.
fn reading(ended: TuneRunState, suggested: &[Card]) -> HttpTuneRun {
    HttpTuneRun {
        state: ended,
        stage: TuneStage::Checking,
        candidates: 7,
        checked: 2,
        to_check: 6,
        started_at: Utc::now(),
        cuts: Vec::new(),
        adds: suggested.iter().map(add).collect(),
        runs_left: 2,
        failure: None,
    }
}

/// The ticket of the request in `effects` that asks for adds or reads a run.
fn run_ticket(effects: &[Effect]) -> Ticket {
    effects
        .iter()
        .find_map(|e| match e {
            Effect::AskAdds { ticket, .. } | Effect::ReadRun { ticket, .. } => Some(*ticket),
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
        .find_map(|e| {
            let Effect::Pile(effect) = e else {
                return None;
            };
            if let add_cards::Effect::FetchDeck { ticket, .. }
            | add_cards::Effect::AddCard { ticket, .. }
            | add_cards::Effect::TakeUndo { ticket, .. } = &**effect
            {
                Some(*ticket)
            } else {
                None
            }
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
            | Effect::AskAdds { .. }
            | Effect::ReadRun { .. }
            | Effect::Rate { .. }
            | Effect::FetchCard { .. } => None,
        })
        .collect()
}

/// The cards `effects` asks to be fetched, in order.
fn fetched(effects: &[Effect]) -> Vec<Uuid> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::FetchCard { card_id } => Some(*card_id),
            Effect::Pile(_)
            | Effect::AskAdds { .. }
            | Effect::ReadRun { .. }
            | Effect::Rate { .. }
            | Effect::Record { .. } => None,
        })
        .collect()
}

/// The printing IDs of `cards`.
fn ids(cards: &[Card]) -> Vec<Uuid> {
    cards.iter().map(|card| card.scryfall_data.id).collect()
}

/// The name of the card on top.
fn top(state: &State) -> Option<String> {
    state.current().map(|card| card.scryfall_data.name.clone())
}

/// The names in the swipe stack, from the top.
fn stacked(state: &State) -> Vec<String> {
    let window = state.window().iter();
    window.map(|card| card.scryfall_data.name.clone()).collect()
}

/// Hands the pile `action`.
fn pile(state: &mut State, action: add_cards::Action) -> Vec<Effect> {
    state.update(Action::Pile(Box::new(action)))
}

/// A visit opened for `built` with `run_id`, and what landing the deck asked for.
fn opened_with(built: &Deck, run_id: Option<Uuid>) -> (State, Vec<Effect>) {
    let mut state = State::new();
    let deck_id = built.deck_profile.id;
    let effects = state.update(Action::Open { deck_id, run_id });
    let ticket = pile_ticket(&effects);
    let deck = Box::new(built.clone());
    let landed = pile(&mut state, add_cards::Action::DeckLoaded { ticket, deck });
    (state, landed)
}

/// A visit whose deck is in and whose adds are asked for, with the ask's ticket.
fn opened(built: &Deck) -> (State, Ticket) {
    let (state, landed) = opened_with(built, None);
    let ticket = run_ticket(&landed);
    (state, ticket)
}

/// A visit whose run is at work, with the first reading's ticket.
fn running(built: &Deck) -> (State, Ticket) {
    let (mut state, ticket) = opened(built);
    let reply = Box::new(HttpTuneCuts::Running {
        run_id: RUN,
        runs_left: 2,
    });
    let effects = state.update(Action::Asked { ticket, reply });
    let ticket = run_ticket(&effects);
    (state, ticket)
}

/// A visit whose run finished with adds of `suggested`, every card in.
fn with_adds(built: &Deck, suggested: &[Card]) -> State {
    let (mut state, ticket) = running(built);
    let run = Box::new(reading(TuneRunState::Done, suggested));
    drop(state.update(Action::Read { ticket, run }));
    for card in suggested {
        drop(state.update(Action::Fetched(Box::new(card.clone()))));
    }
    state
}

fn thumbs_down() -> Sent {
    Sent {
        verdict: TuneVerdict::Down,
        reason: Some(TuneRatingReason::GoodInDeck),
        note: Some("Not for this deck".to_owned()),
    }
}

#[test]
fn nothing_is_asked_of_tune_before_the_deck_is_in() {
    let built = deck_of(&["Ant"]);
    let mut state = State::new();
    let deck_id = built.deck_profile.id;
    let effects = state.update(Action::Open {
        deck_id,
        run_id: None,
    });
    assert!(
        matches!(
            effects.as_slice(),
            [Effect::Pile(e)] if matches!(**e, add_cards::Effect::FetchDeck { deck_id: id, .. } if id == deck_id)
        ),
        "{effects:?}"
    );
    assert_eq!(state.view(), View::Waiting);
    assert_eq!(state.status_line().as_deref(), Some(READING));
}

#[test]
fn a_deck_that_fails_to_load_asks_nothing_and_retry_fetches_it_again() {
    let built = deck_of(&["Ant"]);
    let mut state = State::new();
    let deck_id = built.deck_profile.id;
    let effects = state.update(Action::Open {
        deck_id,
        run_id: None,
    });
    let ticket = pile_ticket(&effects);
    let failed = pile(&mut state, add_cards::Action::Failed { ticket });
    assert_eq!(failed, []);
    assert_eq!(state.view(), View::DeckFailed);

    let again = state.update(Action::Retry);
    assert!(
        matches!(
            again.as_slice(),
            [Effect::Pile(e)] if matches!(**e, add_cards::Effect::FetchDeck { .. })
        ),
        "{again:?}"
    );
    let ticket = pile_ticket(&again);
    let deck = Box::new(built);
    let landed = pile(&mut state, add_cards::Action::DeckLoaded { ticket, deck });
    assert!(
        matches!(landed.as_slice(), [Effect::AskAdds { .. }]),
        "{landed:?}"
    );
}

#[test]
fn the_ask_is_the_adds_call_and_a_running_reply_starts_reading() {
    let built = deck_of(&["Ant"]);
    let (mut state, landed) = opened_with(&built, None);
    let [Effect::AskAdds { ticket, deck_id }] = landed.as_slice() else {
        panic!("{landed:?}");
    };
    assert_eq!(*deck_id, built.deck_profile.id);

    let reply = Box::new(HttpTuneCuts::Running {
        run_id: RUN,
        runs_left: 2,
    });
    let effects = state.update(Action::Asked {
        ticket: *ticket,
        reply,
    });
    assert!(
        matches!(
            effects.as_slice(),
            [Effect::ReadRun {
                run_id: RUN,
                wait: false,
                ..
            }]
        ),
        "{effects:?}"
    );
    assert!(state.running());
    assert!(state.steps().is_some());

    // A run still at work is read again after a wait.
    let ticket = run_ticket(&effects);
    let run = Box::new(reading(TuneRunState::Running, &[]));
    let effects = state.update(Action::Read { ticket, run });
    assert!(
        matches!(
            effects.as_slice(),
            [Effect::ReadRun {
                run_id: RUN,
                wait: true,
                ..
            }]
        ),
        "{effects:?}"
    );
    assert_eq!(state.view(), View::Waiting);
    assert_eq!(state.left(), Some(RUN));
}

#[test]
fn each_stopped_reply_shows_its_state() {
    let replies = [
        (HttpTuneCuts::NoRunsLeft, Stopped::NoRunsLeft),
        (HttpTuneCuts::Paused, Stopped::Paused),
        (HttpTuneCuts::Down, Stopped::Down),
        (HttpTuneCuts::Off, Stopped::Off),
    ];
    for (reply, why) in replies {
        let built = deck_of(&["Ant"]);
        let (mut state, ticket) = opened(&built);
        let reply = Box::new(reply);
        let effects = state.update(Action::Asked { ticket, reply });
        assert_eq!(effects, [], "{why:?}");
        assert_eq!(state.view(), View::Stopped(why));
        assert!(!state.running(), "{why:?}");
        assert_eq!(state.left(), None, "{why:?}: the next visit asks");
    }
}

#[test]
fn cards_are_fetched_and_dealt_in_the_runs_order_and_a_late_card_holds_back_the_later_ones() {
    let built = deck_of(&["Ant"]);
    let suggested = cards(&["Bat", "Cat", "Dog"]);
    let (mut state, ticket) = running(&built);
    let run = Box::new(reading(TuneRunState::Running, &suggested));
    let effects = state.update(Action::Read { ticket, run });
    assert_eq!(fetched(&effects), ids(&suggested));
    assert_eq!(state.view(), View::Waiting);

    drop(state.update(Action::Fetched(Box::new(suggested[2].clone()))));
    assert_eq!(state.view(), View::Waiting, "Dog waits for Bat and Cat");
    drop(state.update(Action::Fetched(Box::new(suggested[0].clone()))));
    assert_eq!(top(&state).as_deref(), Some("Bat"));
    assert_eq!(stacked(&state), ["Bat"], "Dog waits for Cat");
    let View::Card { add: shown, full } = state.view() else {
        panic!("{:?}", state.view());
    };
    assert_eq!(*shown, add(&suggested[0]));
    assert_eq!(full, None);
    assert_eq!(state.status_line(), None);

    let effects = state.update(Action::Fetched(Box::new(suggested[1].clone())));
    assert_eq!(effects, [], "no card is asked for twice");
    assert_eq!(stacked(&state), ["Bat", "Cat", "Dog"]);
    assert_eq!(state.count(), None, "more may come");
}

#[test]
fn a_card_already_shown_stays_put_when_more_arrive() {
    let built = deck_of(&["Ant"]);
    let suggested = cards(&["Bat", "Cat", "Dog"]);
    let (mut state, ticket) = running(&built);
    let run = Box::new(reading(TuneRunState::Running, &suggested[..1]));
    let effects = state.update(Action::Read { ticket, run });
    drop(state.update(Action::Fetched(Box::new(suggested[0].clone()))));
    assert_eq!(stacked(&state), ["Bat"]);

    let ticket = run_ticket(&effects);
    let run = Box::new(reading(TuneRunState::Running, &suggested[..2]));
    let effects = state.update(Action::Read { ticket, run });
    assert_eq!(fetched(&effects), ids(&suggested[1..2]));
    drop(state.update(Action::Fetched(Box::new(suggested[1].clone()))));
    assert_eq!(stacked(&state), ["Bat", "Cat"]);

    // A card swiped while the run still works stays swiped when the rest arrive.
    drop(state.update(Action::Skip));
    let ticket = run_ticket(&effects);
    let run = Box::new(reading(TuneRunState::Done, &suggested));
    drop(state.update(Action::Read { ticket, run }));
    drop(state.update(Action::Fetched(Box::new(suggested[2].clone()))));
    assert_eq!(stacked(&state), ["Cat", "Dog"]);
    assert_eq!(state.count(), Some((2, 3)));
}

#[test]
fn a_card_whose_fetch_fails_is_left_out_and_the_next_one_is_dealt() {
    let built = deck_of(&["Ant"]);
    let suggested = cards(&["Bat", "Cat"]);
    let (mut state, ticket) = running(&built);
    let run = Box::new(reading(TuneRunState::Done, &suggested));
    drop(state.update(Action::Read { ticket, run }));
    drop(state.update(Action::Fetched(Box::new(suggested[1].clone()))));
    assert_eq!(state.view(), View::Waiting);

    let card_id = suggested[0].scryfall_data.id;
    let effects = state.update(Action::FetchFailed { card_id });
    assert_eq!(effects, []);
    assert_eq!(stacked(&state), ["Cat"]);
    assert_eq!(state.count(), Some((1, 1)));
}

#[test]
fn a_right_swipe_adds_the_card_and_records_add() {
    let built = deck_of(&["Ant"]);
    let suggested = cards(&["Bat", "Cat"]);
    let mut state = with_adds(&built, &suggested);
    assert_eq!(state.count(), Some((1, 2)));

    let effects = state.update(Action::Add);
    let added = effects.iter().find_map(|e| match e {
        Effect::Pile(effect) => {
            if let add_cards::Effect::AddCard { card, deck_id, .. } = &**effect {
                Some((card.scryfall_data.id, *deck_id))
            } else {
                None
            }
        }
        Effect::AskAdds { .. }
        | Effect::ReadRun { .. }
        | Effect::Record { .. }
        | Effect::Rate { .. }
        | Effect::FetchCard { .. } => None,
    });
    let bat = suggested[0].scryfall_data.id;
    assert_eq!(added, Some((bat, built.deck_profile.id)), "{effects:?}");
    assert_eq!(recorded(&effects), [(bat, TuneAction::Add)]);
    assert!(
        effects.contains(&Effect::Record {
            run_id: RUN,
            card_id: bat,
            action: TuneAction::Add,
        }),
        "{effects:?}"
    );
    let confirms = effects
        .iter()
        .any(|e| matches!(e, Effect::Pile(p) if matches!(**p, add_cards::Effect::Confirm(_))));
    assert!(!confirms, "{effects:?}");
    assert_eq!(top(&state).as_deref(), Some("Cat"));
    assert_eq!(state.count(), Some((2, 2)));
}

#[test]
fn a_left_swipe_records_skip_and_writes_no_deck_skip() {
    let built = deck_of(&["Ant"]);
    let suggested = cards(&["Bat", "Cat"]);
    let mut state = with_adds(&built, &suggested);

    let effects = state.update(Action::Skip);
    let bat = suggested[0].scryfall_data.id;
    assert_eq!(
        effects,
        [Effect::Record {
            run_id: RUN,
            card_id: bat,
            action: TuneAction::Skip,
        }],
        "nothing for the deck or its skips"
    );
    assert_eq!(top(&state).as_deref(), Some("Cat"));
}

#[test]
fn undo_takes_back_the_last_swipe_and_records_undo() {
    let built = deck_of(&["Ant"]);
    let suggested = cards(&["Bat", "Cat"]);
    let mut state = with_adds(&built, &suggested);
    assert!(!state.can_undo());
    assert_eq!(state.update(Action::Undo), [], "nothing to undo yet");

    drop(state.update(Action::Skip));
    drop(state.update(Action::Add));
    assert!(state.can_undo());
    assert_eq!(
        state.view(),
        View::End {
            added: 1,
            full: None
        }
    );

    let cat = suggested[1].scryfall_data.id;
    let effects = state.update(Action::Undo);
    assert_eq!(recorded(&effects), [(cat, TuneAction::Undo)]);
    assert_eq!(top(&state).as_deref(), Some("Cat"));

    let bat = suggested[0].scryfall_data.id;
    let effects = state.update(Action::Undo);
    assert_eq!(recorded(&effects), [(bat, TuneAction::Undo)]);
    let unskips = effects.iter().any(
        |e| matches!(e, Effect::Pile(p) if matches!(**p, add_cards::Effect::UnskipCard { .. })),
    );
    assert!(!unskips, "{effects:?}");
    assert_eq!(top(&state).as_deref(), Some("Bat"));
    assert_eq!(state.count(), Some((1, 2)));
}

#[test]
fn a_failed_read_shows_adds_did_not_finish_and_retry_asks_again() {
    let built = deck_of(&["Ant"]);
    let (mut state, ticket) = running(&built);
    let effects = state.update(Action::ReadFailed {
        ticket,
        gone: true,
        answered: true,
    });
    assert_eq!(effects, []);
    assert_eq!(state.view(), View::Failed);
    assert_eq!(state.left(), None, "the next visit asks");

    let again = state.update(Action::Retry);
    let [Effect::AskAdds { deck_id, .. }] = again.as_slice() else {
        panic!("{again:?}");
    };
    assert_eq!(*deck_id, built.deck_profile.id);
    assert_eq!(state.view(), View::Waiting);
    assert_eq!(state.run_id(), None);
}

#[test]
fn a_reading_lost_on_the_way_is_read_again() {
    let built = deck_of(&["Ant"]);
    let (mut state, ticket) = running(&built);
    let effects = state.update(Action::ReadFailed {
        ticket,
        gone: false,
        answered: false,
    });
    assert!(
        matches!(
            effects.as_slice(),
            [Effect::ReadRun {
                run_id: RUN,
                wait: true,
                ..
            }]
        ),
        "{effects:?}"
    );
    assert_eq!(state.view(), View::Waiting);
}

#[test]
fn a_failed_ask_shows_adds_did_not_finish() {
    let built = deck_of(&["Ant"]);
    let (mut state, ticket) = opened(&built);
    assert_eq!(state.update(Action::AskFailed { ticket }), []);
    assert_eq!(state.view(), View::Failed);
}

#[test]
fn a_run_the_provider_turned_away_ends_on_down() {
    let built = deck_of(&["Ant"]);
    let (mut state, ticket) = running(&built);
    let mut run = Box::new(reading(TuneRunState::Failed, &[]));
    run.failure = Some(TuneFailure::ProviderDown);
    drop(state.update(Action::Read { ticket, run }));
    assert_eq!(state.view(), View::Down);
}

#[test]
fn a_run_with_no_cards_says_nothing_to_add() {
    let built = deck_of(&["Ant"]);
    let state = with_adds(&built, &[]);
    assert_eq!(state.view(), View::NoAdds);
    assert_eq!(state.count(), None);
    assert!(!state.running());
}

#[test]
fn the_end_summary_counts_the_cards_added() {
    let built = deck_of(&["Ant"]);
    let suggested = cards(&["Bat", "Cat", "Dog"]);
    let mut state = with_adds(&built, &suggested);
    drop(state.update(Action::Add));
    drop(state.update(Action::Skip));
    assert!(matches!(state.view(), View::Card { .. }));
    drop(state.update(Action::Add));
    let view = state.view();
    assert_eq!(
        view,
        View::End {
            added: 2,
            full: None
        }
    );
    assert!(!view.offers_cuts());
    assert_eq!(added_count(2), "2 cards added");

    drop(state.update(Action::Undo));
    drop(state.update(Action::Skip));
    assert_eq!(
        state.view(),
        View::End {
            added: 1,
            full: None
        }
    );
}

#[test]
fn an_add_the_server_refuses_because_the_deck_holds_it_is_not_counted_or_offered_again() {
    let built = deck_of(&["Ant"]);
    let suggested = cards(&["Bat", "Cat"]);
    let mut state = with_adds(&built, &suggested);
    let effects = state.update(Action::Add);
    let ticket = pile_ticket(&effects);
    let refused = pile(&mut state, add_cards::Action::AlreadyIn { ticket });
    let searches = refused.iter().any(|e| {
        matches!(
            e,
            Effect::Pile(p) if matches!(**p, add_cards::Effect::Rerun | add_cards::Effect::SetFilter(_))
        )
    });
    assert!(!searches, "{refused:?}");
    assert_eq!(top(&state).as_deref(), Some("Cat"));
    assert_eq!(state.count(), Some((1, 1)));
    assert!(!state.can_undo());

    drop(state.update(Action::Skip));
    assert_eq!(
        state.view(),
        View::End {
            added: 0,
            full: None
        }
    );
}

#[test]
fn a_full_deck_carries_its_line_with_its_own_numbers_and_the_end_offers_cuts() {
    let built = oathbreaker_deck(60);
    let suggested = cards(&["Bat"]);
    let mut state = with_adds(&built, &suggested);
    let line = "Your deck is at 60 of 60. Each card you add needs a cut.";
    assert_eq!(state.full().as_deref(), Some(line));
    let View::Card { full, .. } = state.view() else {
        panic!("{:?}", state.view());
    };
    assert_eq!(full.as_deref(), Some(line));

    drop(state.update(Action::Skip));
    let view = state.view();
    assert_eq!(
        view,
        View::End {
            added: 0,
            full: Some(line.to_owned())
        }
    );
    assert!(view.offers_cuts());
    assert_eq!(
        full_deck(100, 100),
        "Your deck is at 100 of 100. Each card you add needs a cut."
    );
}

#[test]
fn the_add_that_fills_the_deck_brings_the_line_with_the_new_count() {
    let built = oathbreaker_deck(59);
    let suggested = cards(&["Bat", "Cat"]);
    let mut state = with_adds(&built, &suggested);
    assert_eq!(state.full(), None);

    drop(state.update(Action::Add));
    let line = "Your deck is at 60 of 60. Each card you add needs a cut.";
    let View::Card { full, .. } = state.view() else {
        panic!("{:?}", state.view());
    };
    assert_eq!(full.as_deref(), Some(line));
}

#[test]
fn opening_with_a_run_reads_it_without_asking_and_leaves_out_a_card_the_deck_holds() {
    let suggested = cards(&["Bat", "Cat", "Dog"]);
    // Bat was added before the screen was left.
    let mut profile = deck_profile("Grow");
    profile.format = Some(Format::Commander);
    let built = deck(profile, vec![card("Ant"), suggested[0].clone()]);

    let (mut state, landed) = opened_with(&built, Some(RUN));
    assert!(
        matches!(
            landed.as_slice(),
            [Effect::ReadRun {
                run_id: RUN,
                wait: false,
                ..
            }]
        ),
        "{landed:?}"
    );
    let ticket = run_ticket(&landed);
    let run = Box::new(reading(TuneRunState::Done, &suggested));
    drop(state.update(Action::Read { ticket, run }));
    for card in &suggested {
        drop(state.update(Action::Fetched(Box::new(card.clone()))));
    }
    assert_eq!(stacked(&state), ["Cat", "Dog"]);
    assert_eq!(state.count(), Some((1, 2)));
    assert!(!state.can_undo(), "the swipes before the leave are gone");
    assert_eq!(state.left(), Some(RUN));
}

#[test]
fn a_run_come_back_to_with_every_card_in_the_deck_has_nothing_to_add() {
    let suggested = cards(&["Bat"]);
    let built = deck(deck_profile("Grow"), suggested.clone());
    let (mut state, landed) = opened_with(&built, Some(RUN));
    let ticket = run_ticket(&landed);
    let run = Box::new(reading(TuneRunState::Done, &suggested));
    drop(state.update(Action::Read { ticket, run }));
    drop(state.update(Action::Fetched(Box::new(suggested[0].clone()))));
    assert_eq!(state.view(), View::NoAdds);
}

#[test]
fn a_rating_goes_out_for_the_card_on_top_and_the_add_reads_as_rated() {
    let built = deck_of(&["Ant"]);
    let suggested = cards(&["Bat", "Cat"]);
    let mut state = with_adds(&built, &suggested);
    let bat = suggested[0].scryfall_data.id;

    let effects = state.update(Action::Rate(thumbs_down()));
    assert_eq!(
        effects,
        [Effect::Rate {
            run_id: RUN,
            rating: HttpTuneRating {
                scryfall_data_id: bat,
                verdict: TuneVerdict::Down,
                reason: Some(TuneRatingReason::GoodInDeck),
                note: Some("Not for this deck".to_owned()),
            },
        }]
    );
    assert!(effects.iter().all(Effect::outlives_screen));
    let View::Card { add: shown, .. } = state.view() else {
        panic!("{:?}", state.view());
    };
    assert!(shown.rated);
    assert_eq!(shown.verdict, None, "not until the server takes it");
    assert_eq!(state.rating().map(|attempt| attempt.number), Some(1));

    let accepted = true;
    let card_id = bat;
    assert_eq!(state.update(Action::Rated { card_id, accepted }), []);
    let View::Card { add: shown, .. } = state.view() else {
        panic!("{:?}", state.view());
    };
    assert_eq!(shown.verdict, Some(TuneVerdict::Down));

    drop(state.update(Action::Skip));
    let View::Card { add: next, .. } = state.view() else {
        panic!("{:?}", state.view());
    };
    assert!(!next.rated, "the next add has its own rating");
}

#[test]
fn opening_the_full_reason_records_more() {
    let built = deck_of(&["Ant"]);
    let suggested = cards(&["Bat"]);
    let mut state = with_adds(&built, &suggested);
    let bat = suggested[0].scryfall_data.id;
    let effects = state.update(Action::More);
    assert_eq!(recorded(&effects), [(bat, TuneAction::More)]);
}

#[test]
fn a_reply_to_an_older_request_changes_nothing() {
    let built = deck_of(&["Ant"]);
    let (mut state, ticket) = opened(&built);
    let reply = Box::new(HttpTuneCuts::Running {
        run_id: RUN,
        runs_left: 2,
    });
    drop(state.update(Action::Asked { ticket, reply }));
    let effects = state.update(Action::Asked {
        ticket,
        reply: Box::new(HttpTuneCuts::Off),
    });
    assert_eq!(effects, []);
    assert_eq!(state.view(), View::Waiting);
}

#[test]
fn the_words_read_as_agreed() {
    assert_eq!(TITLE, "Adds");
    assert_eq!(PICKING, "Picking adds");
    assert_eq!(DID_NOT_FINISH, "Adds didn't finish");
    assert_eq!(NO_ADDS, "Nothing to add here");
    assert_eq!(added_count(0), "Nothing added");
    assert_eq!(added_count(1), "1 card added");
    assert_eq!(added_count(3), "3 cards added");
    assert_eq!((ADD, SKIP), ("Add", "Skip"));
}

#[test]
fn the_status_line_says_picking_adds_while_the_run_picks() {
    let built = deck_of(&["Ant"]);
    let (mut state, ticket) = running(&built);
    let mut run = Box::new(reading(TuneRunState::Running, &[]));
    run.stage = TuneStage::Picking;
    drop(state.update(Action::Read { ticket, run }));
    assert_eq!(state.status_line().as_deref(), Some(PICKING));
}

#[test]
fn a_run_of_adds_never_deals_the_runs_cuts() {
    let built = deck_of(&["Ant"]);
    let (mut state, ticket) = running(&built);
    let mut run = Box::new(reading(TuneRunState::Done, &[]));
    run.cuts = vec![add(&built.entries[0].card)];
    let effects = state.update(Action::Read { ticket, run });
    assert_eq!(effects, [], "no cut's card is fetched");
    assert_eq!(state.view(), View::NoAdds);
}

/// The names of the end screen's rows, with each row's copies.
fn listed(state: &State) -> Vec<(String, i32)> {
    let rows = state.added_rows().into_iter();
    rows.filter_map(|row| match row {
        CutRow::Card { card, copies } => Some((card.scryfall_data.name.clone(), copies)),
        CutRow::Loading(_) => None,
    })
    .collect()
}

#[test]
fn the_hint_has_the_swipes_the_reason_and_where_the_reasons_come_from() {
    let hint = adds_hint();
    assert_eq!(hint.title, "Adds");
    let text = |text: &str| Span::Text(text.to_owned());
    let emph = |text: &str, role| Span::Emph {
        text: text.to_owned(),
        role,
    };
    assert_eq!(
        hint.blocks,
        [
            Block::Line(vec![
                text("Swipe "),
                emph("right", Role::Success),
                text(" to add the card, "),
                emph("left", Role::Plain),
                text(" to skip it and "),
                emph("down", Role::Plain),
                text(" to undo."),
            ]),
            Block::Line(vec![text("Press the reason to read all of it.")]),
            Block::Line(vec![text(
                "The reasons are written by AI from the deck's cards, which are sent to an AI provider."
            )]),
        ]
    );
}

#[test]
fn the_end_lists_the_cards_added_in_order_less_an_add_undone() {
    let built = deck_of(&["Ant"]);
    let suggested = cards(&["Bat", "Cat"]);
    let mut state = with_adds(&built, &suggested);
    assert_eq!(listed(&state), [], "nothing added yet");

    drop(state.update(Action::Add));
    drop(state.update(Action::Add));
    assert_eq!(
        listed(&state),
        [("Bat".to_owned(), 1), ("Cat".to_owned(), 1)]
    );

    drop(state.update(Action::Undo));
    assert_eq!(listed(&state), [("Bat".to_owned(), 1)]);
}

#[test]
fn a_card_passed_is_not_listed_at_the_end() {
    let built = deck_of(&["Ant"]);
    let suggested = cards(&["Bat", "Cat"]);
    let mut state = with_adds(&built, &suggested);
    drop(state.update(Action::Skip));
    drop(state.update(Action::Add));
    assert_eq!(
        state.view(),
        View::End {
            added: 1,
            full: None
        }
    );
    assert_eq!(listed(&state), [("Cat".to_owned(), 1)]);
}

#[test]
fn the_deck_drawer_is_titled_adds_to_the_deck() {
    let built = deck_of(&["Cat"]);
    let (state, _) = opened(&built);
    let drawer = state.drawer().expect("the deck is in");
    assert_eq!(
        drawer.title(),
        format!("Adds to {}", built.deck_profile.name)
    );
    assert_eq!(
        state.pile_state().drawer().map(|d| d.verb),
        Some(Verb::AddTo),
        "Add's own drawer keeps its verb"
    );
}

/// A visit come back to [`RUN`], finished with adds of `suggested`, every card in.
fn come_back_to(built: &Deck, suggested: &[Card]) -> State {
    let (mut state, landed) = opened_with(built, Some(RUN));
    let ticket = run_ticket(&landed);
    let run = Box::new(reading(TuneRunState::Done, suggested));
    drop(state.update(Action::Read { ticket, run }));
    for card in suggested {
        drop(state.update(Action::Fetched(Box::new(card.clone()))));
    }
    state
}

#[test]
fn the_end_of_a_run_come_back_to_counts_the_cards_added_before_the_leave() {
    let suggested = cards(&["Bat", "Cat", "Dog", "Eel", "Fox"]);
    // Bat and Dog were added before the screen was left.
    let held = vec![card("Ant"), suggested[0].clone(), suggested[2].clone()];
    let built = deck(deck_profile("Grow"), held);
    let mut state = come_back_to(&built, &suggested);
    assert_eq!(stacked(&state), ["Cat", "Eel", "Fox"]);

    drop(state.update(Action::Skip));
    drop(state.update(Action::Add));
    drop(state.update(Action::Skip));
    let view = state.view();
    assert!(matches!(view, View::End { added: 3, .. }), "{view:?}");
    assert_eq!(
        listed(&state),
        [
            ("Bat".to_owned(), 1),
            ("Dog".to_owned(), 1),
            ("Eel".to_owned(), 1)
        ]
    );
}

#[test]
fn an_add_undone_on_a_run_come_back_to_leaves_the_cards_added_before_the_leave() {
    let suggested = cards(&["Bat", "Cat", "Dog"]);
    // Bat was added before the screen was left.
    let built = deck(
        deck_profile("Grow"),
        vec![card("Ant"), suggested[0].clone()],
    );
    let mut state = come_back_to(&built, &suggested);

    drop(state.update(Action::Add));
    drop(state.update(Action::Undo));
    drop(state.update(Action::Skip));
    drop(state.update(Action::Skip));
    let view = state.view();
    assert!(matches!(view, View::End { added: 1, .. }), "{view:?}");
    assert_eq!(listed(&state), [("Bat".to_owned(), 1)]);
}

/// A visit opened with no run, its ask answered with [`RUN`], finished with adds of
/// `suggested`, every card in.
fn asked_and_answered_with(built: &Deck, suggested: &[Card]) -> State {
    let (mut state, ticket) = opened(built);
    let reply = Box::new(HttpTuneCuts::Running {
        run_id: RUN,
        runs_left: 2,
    });
    let effects = state.update(Action::Asked { ticket, reply });
    let ticket = run_ticket(&effects);
    let run = Box::new(reading(TuneRunState::Done, suggested));
    drop(state.update(Action::Read { ticket, run }));
    for card in suggested {
        drop(state.update(Action::Fetched(Box::new(card.clone()))));
    }
    state
}

#[test]
fn the_end_of_a_run_asked_for_counts_the_cards_of_it_the_deck_holds() {
    let suggested = cards(&["Bat", "Cat", "Dog", "Eel", "Fox"]);
    // The server answers the ask with a run whose Bat and Dog the deck gained.
    let held = vec![card("Ant"), suggested[0].clone(), suggested[2].clone()];
    let built = deck(deck_profile("Grow"), held);
    let mut state = asked_and_answered_with(&built, &suggested);
    assert_eq!(stacked(&state), ["Cat", "Eel", "Fox"]);

    drop(state.update(Action::Add));
    drop(state.update(Action::Skip));
    drop(state.update(Action::Skip));
    let view = state.view();
    assert!(matches!(view, View::End { added: 3, .. }), "{view:?}");
    assert_eq!(
        listed(&state),
        [
            ("Bat".to_owned(), 1),
            ("Dog".to_owned(), 1),
            ("Cat".to_owned(), 1)
        ]
    );
}

#[test]
fn an_add_undone_on_a_run_asked_for_leaves_the_cards_of_it_the_deck_holds() {
    let suggested = cards(&["Bat", "Cat", "Dog", "Eel", "Fox"]);
    let held = vec![card("Ant"), suggested[0].clone(), suggested[2].clone()];
    let built = deck(deck_profile("Grow"), held);
    let mut state = asked_and_answered_with(&built, &suggested);

    drop(state.update(Action::Add));
    drop(state.update(Action::Undo));
    drop(state.update(Action::Skip));
    drop(state.update(Action::Skip));
    drop(state.update(Action::Skip));
    let view = state.view();
    assert!(matches!(view, View::End { added: 2, .. }), "{view:?}");
    assert_eq!(
        listed(&state),
        [("Bat".to_owned(), 1), ("Dog".to_owned(), 1)]
    );
}

#[test]
fn a_visit_to_a_run_that_names_no_card_of_the_deck_counts_only_its_own_adds() {
    let built = deck_of(&["Ant"]);
    let suggested = cards(&["Bat", "Cat", "Dog"]);
    let mut state = with_adds(&built, &suggested);
    drop(state.update(Action::Add));
    drop(state.update(Action::Skip));
    drop(state.update(Action::Add));
    let view = state.view();
    assert!(matches!(view, View::End { added: 2, .. }), "{view:?}");
    assert_eq!(
        listed(&state),
        [("Bat".to_owned(), 1), ("Dog".to_owned(), 1)]
    );
}

/// Adds the card on top, the server making it.
fn added(state: &mut State) {
    let card = state.current().cloned().unwrap();
    let ticket = pile_ticket(&state.update(Action::Add));
    drop(pile(state, answered(ticket, &card)));
}

/// The server's answer to the add of `card` that holds `ticket`.
fn answered(ticket: Ticket, card: &Card) -> add_cards::Action {
    add_cards::Action::Added {
        ticket,
        deck_card: Box::new(DeckCard {
            deck_id: Uuid::nil(),
            scryfall_data_id: card.scryfall_data.id,
            oracle_id: card.scryfall_data.oracle_id.unwrap_or_default(),
            quantity: Quantity::one(),
            board: Board::Deck,
            mvp_at: None,
            flagged: false,
            finish: CardFinish::Nonfoil,
        }),
    }
}

/// Undoes the add of `card`, the newest swipe, and returns the ticket of its delete, still out.
fn undoing(state: &mut State, card: &Card) -> Ticket {
    let ticket = pile_ticket(&state.update(Action::Undo));
    let taken = Some(UndoAction::Added {
        card_id: card.scryfall_data.id,
        card_name: card.scryfall_data.name.clone(),
    });
    let effects = pile(state, add_cards::Action::Taken { ticket, taken });
    effects
        .iter()
        .find_map(|e| match e {
            Effect::Pile(effect) => {
                if let add_cards::Effect::UndoAdd { ticket, .. } = &**effect {
                    Some(*ticket)
                } else {
                    None
                }
            }
            Effect::AskAdds { .. }
            | Effect::ReadRun { .. }
            | Effect::Record { .. }
            | Effect::Rate { .. }
            | Effect::FetchCard { .. } => None,
        })
        .unwrap_or_else(|| panic!("no delete in {effects:?}"))
}

#[test]
fn an_add_whose_undo_the_server_refused_is_in_the_end() {
    let built = deck_of(&["Ant"]);
    let suggested = cards(&["Bat", "Cat"]);
    let mut state = with_adds(&built, &suggested);
    added(&mut state);
    let ticket = undoing(&mut state, &suggested[0]);
    assert_eq!(listed(&state), [], "undone while the delete is out");

    drop(pile(&mut state, add_cards::Action::Failed { ticket }));
    assert_eq!(top(&state).as_deref(), Some("Cat"));
    drop(state.update(Action::Skip));
    let view = state.view();
    assert!(matches!(view, View::End { added: 1, .. }), "{view:?}");
    assert_eq!(listed(&state), [("Bat".to_owned(), 1)]);
}

#[test]
fn an_add_undone_after_a_refused_undo_is_the_one_that_leaves_the_end() {
    let built = deck_of(&["Ant"]);
    let suggested = cards(&["Bat", "Cat"]);
    let mut state = with_adds(&built, &suggested);
    added(&mut state);
    let ticket = undoing(&mut state, &suggested[0]);
    drop(pile(&mut state, add_cards::Action::Failed { ticket }));

    added(&mut state);
    assert_eq!(
        listed(&state),
        [("Bat".to_owned(), 1), ("Cat".to_owned(), 1)]
    );
    let ticket = undoing(&mut state, &suggested[1]);
    drop(pile(&mut state, add_cards::Action::Landed { ticket }));
    assert_eq!(top(&state).as_deref(), Some("Cat"));
    assert_eq!(listed(&state), [("Bat".to_owned(), 1)]);
}

#[test]
fn an_add_undone_while_out_whose_delete_is_refused_is_in_the_end() {
    let built = deck_of(&["Ant"]);
    let suggested = cards(&["Bat", "Cat"]);
    let mut state = with_adds(&built, &suggested);
    let bat = &suggested[0];
    let ticket = pile_ticket(&state.update(Action::Add));
    drop(state.update(Action::Undo));
    drop(pile(&mut state, answered(ticket, bat)));
    assert_eq!(top(&state).as_deref(), Some("Bat"));
    assert_eq!(listed(&state), []);

    let refused = add_cards::Action::ReversalRefused(Reversal::Add(bat.scryfall_data.id));
    drop(pile(&mut state, refused));
    assert_eq!(top(&state).as_deref(), Some("Cat"));
    drop(state.update(Action::Skip));
    let view = state.view();
    assert!(matches!(view, View::End { added: 1, .. }), "{view:?}");
    assert_eq!(listed(&state), [("Bat".to_owned(), 1)]);
}

#[test]
fn an_undo_refused_after_a_retry_counts_its_add_and_offers_no_undo_of_it() {
    let built = deck_of(&["Ant"]);
    let suggested = cards(&["Bat", "Cat"]);
    let (mut state, ticket) = running(&built);
    let run = Box::new(reading(TuneRunState::Failed, &suggested[..1]));
    drop(state.update(Action::Read { ticket, run }));
    drop(state.update(Action::Fetched(Box::new(suggested[0].clone()))));
    added(&mut state);
    let delete = undoing(&mut state, &suggested[0]);

    let ticket = run_ticket(&state.update(Action::Retry));
    let reply = Box::new(HttpTuneCuts::Running {
        run_id: RUN,
        runs_left: 1,
    });
    let ticket = run_ticket(&state.update(Action::Asked { ticket, reply }));
    let run = Box::new(reading(TuneRunState::Done, &suggested[1..]));
    drop(state.update(Action::Read { ticket, run }));
    drop(state.update(Action::Fetched(Box::new(suggested[1].clone()))));
    assert_eq!(state.count(), Some((1, 1)));

    drop(pile(
        &mut state,
        add_cards::Action::Failed { ticket: delete },
    ));
    assert_eq!(top(&state).as_deref(), Some("Cat"));
    assert!(!state.can_undo(), "made on the run since retried");
    assert_eq!(state.count(), Some((1, 1)));
    assert_eq!(listed(&state), [("Bat".to_owned(), 1)]);
}
