use zwipe_core::domain::deck::{DeckProfile, Quantity};
use zwipe_core::http::helpers::Patch;

use super::*;
use crate::test_support::{card, deck, deck_profile};
use crate::toast::{NORMAL, QUICK};

/// No effects.
const NOTHING: [Effect; 0] = [];

/// A state that has sent `Load` for `profile`'s deck, with the fetch's ticket.
fn loading(profile: &DeckProfile) -> (State, Ticket) {
    let mut state = State::new();
    let effects = state.update(Action::Load {
        deck_id: profile.id,
        filter: CardQueryBuilder::default(),
    });
    let [
        Effect::OfferHint(OneTimeHint::RemoveDeckCards),
        Effect::FetchDeck { ticket, deck_id },
    ] = effects.as_slice()
    else {
        panic!("Load offers the hint and fetches the deck: {effects:?}");
    };
    assert_eq!(*deck_id, profile.id);
    (state, *ticket)
}

/// A state with `built` loaded.
fn loaded(built: Deck) -> State {
    let (mut state, ticket) = loading(&built.deck_profile);
    let effects = state.update(Action::Loaded {
        ticket,
        deck: Box::new(built),
    });
    assert_eq!(effects, Vec::new(), "loading asks for nothing more");
    state
}

/// A deck of `names`, one copy each on the main board.
fn deck_of(names: &[&str]) -> Deck {
    deck(
        deck_profile("Trim"),
        names.iter().map(|name| card(name)).collect(),
    )
}

/// The names of the stack's cards, in order.
fn names(state: &State) -> Vec<String> {
    state
        .cards()
        .iter()
        .map(|c| c.scryfall_data.name.clone())
        .collect()
}

/// The name of the card on top.
fn top(state: &State) -> Option<String> {
    state.current().map(|c| c.scryfall_data.name.clone())
}

/// The toasts in `effects`.
fn toasts(effects: &[Effect]) -> Vec<Toast> {
    effects
        .iter()
        .filter_map(|e| {
            if let Effect::Toast(toast) | Effect::Confirm(toast) = e {
                Some(toast.clone())
            } else {
                None
            }
        })
        .collect()
}

/// The ticket of the first request in `effects`.
fn ticket_of(effects: &[Effect]) -> Ticket {
    effects
        .iter()
        .find_map(|e| {
            if let Effect::DeleteDeckCard { ticket, .. }
            | Effect::MoveDeckCard { ticket, .. }
            | Effect::TakeUndo { ticket, .. }
            | Effect::RestoreDeckCard { ticket, .. }
            | Effect::RestoreBoard { ticket, .. }
            | Effect::FetchDeck { ticket, .. } = e
            {
                Some(*ticket)
            } else {
                None
            }
        })
        .unwrap_or_else(|| panic!("no request in {effects:?}"))
}

/// The deck as `state` holds it now, for a server that agrees with it.
fn server_deck(state: &State) -> Deck {
    Deck {
        deck_profile: state.profile.clone().expect("loaded"),
        command_zone_cards: state.command_zone_cards.clone(),
        entries: state.entries.clone(),
        warnings: Vec::new(),
    }
}

/// Answers the deck's fetch again in `effects` with `server`, the deck as the server holds it,
/// then its confirming read with the same deck.
fn resync(state: &mut State, effects: &[Effect], server: Deck) -> Vec<Effect> {
    let ticket = effects
        .iter()
        .find_map(|e| {
            if let Effect::FetchDeck { ticket, .. } = e {
                Some(*ticket)
            } else {
                None
            }
        })
        .unwrap_or_else(|| panic!("no fetch in {effects:?}"));
    let mut effects = state.update(Action::Loaded {
        ticket,
        deck: Box::new(server.clone()),
    });
    let prune = effects
        .iter()
        .position(|e| matches!(e, Effect::PruneUndo { .. }))
        .unwrap_or_else(|| panic!("a resync prunes the undo log: {effects:?}"));
    effects.remove(prune);
    // A resync after a failed write reads the deck once more, for a write that lands late.
    let confirm = effects
        .iter()
        .position(|e| matches!(e, Effect::FetchDeck { .. }))
        .unwrap_or_else(|| panic!("a confirming fetch follows: {effects:?}"));
    let ticket = ticket_of(&[effects.remove(confirm)]);
    let confirmed = state.update(Action::Loaded {
        ticket,
        deck: Box::new(server),
    });
    assert!(
        matches!(confirmed.as_slice(), [Effect::PruneUndo { .. }]),
        "the confirming read only prunes: {confirmed:?}"
    );
    effects
}

/// `effects` from a failed write, less the deck's fetch again that ends them.
fn refetched(mut effects: Vec<Effect>) -> Vec<Effect> {
    let at = effects
        .iter()
        .position(|e| matches!(e, Effect::FetchDeck { .. }))
        .unwrap_or_else(|| panic!("a failed write fetches the deck again: {effects:?}"));
    effects.remove(at);
    effects
}

/// Swipes `action`, lands its request, and returns the undo log entry it recorded.
fn swipe_and_land(state: &mut State, action: Action) -> UndoAction {
    let effects = state.update(action);
    let ticket = ticket_of(&effects);
    match state.update(Action::Landed { ticket }).as_slice() {
        [Effect::RecordUndo { action, .. }] => action.clone(),
        other => panic!("a landed swipe records its undo entry: {other:?}"),
    }
}

/// Undoes the newest swipe and answers the claim with `taken`.
fn undo_with(state: &mut State, taken: Option<UndoAction>) -> Vec<Effect> {
    let effects = state.update(Action::Undo);
    let ticket = ticket_of(&effects);
    state.update(Action::Taken { ticket, taken })
}

#[test]
fn a_new_screen_is_loading_on_the_main_board() {
    let state = State::new();
    assert_eq!(state.status(), Status::Loading);
    assert_eq!(state.board(), BoardFilter::Deck);
    assert!(state.current().is_none());
    assert_eq!(state.window().len(), 0, "no card draws");
}

#[test]
fn load_offers_the_hint_once_per_visit() {
    let profile = deck_profile("Trim");
    let (mut state, _) = loading(&profile);
    let effects = state.update(Action::Load {
        deck_id: profile.id,
        filter: CardQueryBuilder::default(),
    });
    assert!(
        matches!(effects.as_slice(), [Effect::FetchDeck { .. }]),
        "a second Load only fetches: {effects:?}"
    );
    assert_eq!(state.deck_id(), Some(profile.id));
}

#[test]
fn a_loaded_deck_shows_its_main_board() {
    let mut built = deck_of(&["Opt", "Sol Ring", "Shock"]);
    built.entries[2].deck_card.board = Board::Maybeboard;
    let state = loaded(built);
    assert_eq!(state.status(), Status::Loaded);
    assert_eq!(names(&state), ["Opt", "Sol Ring"]);
    assert_eq!(top(&state).as_deref(), Some("Opt"));
    assert_eq!(state.window().len(), 2);
}

#[test]
fn a_gone_deck_is_replaced_by_the_deck_list() {
    let (mut state, ticket) = loading(&deck_profile("Trim"));
    assert_eq!(
        state.update(Action::Gone { ticket }),
        [Effect::Replace(Destination::DeckList)]
    );
    assert_eq!(state.status(), Status::Failed);
}

#[test]
fn a_failed_load_says_so() {
    let (mut state, ticket) = loading(&deck_profile("Trim"));
    assert_eq!(state.update(Action::Failed { ticket }), NOTHING);
    assert_eq!(state.status(), Status::Failed);
}

#[test]
fn retry_fetches_a_deck_that_failed_to_load_until_it_lands() {
    let built = deck_of(&["Opt"]);
    let (mut state, first) = loading(&built.deck_profile);
    assert_eq!(
        state.update(Action::Retry),
        NOTHING,
        "the load is still out"
    );
    let _ = state.update(Action::Failed { ticket: first });
    let second = ticket_of(&state.update(Action::Retry));
    assert_eq!(state.status(), Status::Loading, "the ghosts are back");
    let _ = state.update(Action::Failed { ticket: second });
    assert_eq!(state.status(), Status::Failed, "refused again");
    let third = ticket_of(&state.update(Action::Retry));
    let _ = state.update(Action::Loaded {
        ticket: third,
        deck: Box::new(built),
    });
    assert_eq!(top(&state).as_deref(), Some("Opt"));
    assert_eq!(state.update(Action::Retry), NOTHING, "the deck is in");
}

#[test]
fn a_deck_with_nothing_on_the_board_is_empty() {
    let state = loaded(deck_of(&[]));
    assert_eq!(state.status(), Status::Empty);
    assert!(state.current().is_none());
}

#[test]
fn a_late_load_reply_is_ignored() {
    let built = deck_of(&["Opt"]);
    let (mut state, old) = loading(&built.deck_profile);
    let _ = state.update(Action::Load {
        deck_id: built.deck_profile.id,
        filter: CardQueryBuilder::default(),
    });
    let _ = state.update(Action::Loaded {
        ticket: old,
        deck: Box::new(built),
    });
    assert_eq!(state.status(), Status::Loading, "the old reply landed");
    let _ = state.update(Action::Failed { ticket: old });
    assert_eq!(state.status(), Status::Loading, "the old failure landed");
}

#[test]
fn the_board_chips_pick_what_shows() {
    let mut built = deck_of(&["Opt", "Shock", "Duress"]);
    built.entries[1].deck_card.board = Board::Maybeboard;
    built.entries[2].deck_card.board = Board::Sideboard;
    let mut state = loaded(built);
    let _ = state.update(Action::Keep);
    for (board, want) in [
        (BoardFilter::Maybeboard, vec!["Shock"]),
        (BoardFilter::Sideboard, vec!["Duress"]),
        (BoardFilter::Deck, vec!["Opt"]),
    ] {
        assert_eq!(state.update(Action::PickBoard(board)), NOTHING);
        assert_eq!(state.board(), board);
        assert_eq!(names(&state), want, "board {board:?}");
        assert_eq!(state.index(), 0, "a new pick starts at the first card");
    }
}

#[test]
fn a_board_picked_before_the_deck_loads_applies_once_it_does() {
    let mut built = deck_of(&["Opt", "Shock"]);
    built.entries[1].deck_card.board = Board::Maybeboard;
    let (mut state, ticket) = loading(&built.deck_profile);
    let _ = state.update(Action::PickBoard(BoardFilter::Maybeboard));
    let _ = state.update(Action::Loaded {
        ticket,
        deck: Box::new(built),
    });
    assert_eq!(names(&state), ["Shock"]);
}

#[test]
fn the_filter_narrows_and_sorts_the_stack() {
    let mut state = loaded(deck_of(&["Shock", "Opt", "Opportunity"]));
    let mut filter = CardQueryBuilder::default();
    filter.set_name_contains("Opp");
    let _ = state.update(Action::Filter(filter.clone()));
    assert_eq!(names(&state), ["Opportunity"]);
    assert_eq!(state.filter(), &filter);

    let mut by_name = CardQueryBuilder::default();
    by_name.set_sort(CardSortKey::Name);
    let _ = state.update(Action::Filter(by_name));
    assert_eq!(names(&state), ["Opportunity", "Opt", "Shock"]);
}

#[test]
fn the_filter_keeps_a_card_in_another_language() {
    let mut built = deck_of(&["Shock", "Opt"]);
    built.entries[1].card.scryfall_data.lang = "ja".to_owned();
    let mut state = loaded(built);
    let mut filter = CardQueryBuilder::default();
    filter.set_name_contains("Opt");
    let _ = state.update(Action::Filter(filter));
    assert_eq!(names(&state), ["Opt"]);
}

#[test]
fn the_filter_given_on_load_builds_the_first_stack() {
    let built = deck_of(&["Shock", "Opt"]);
    let mut filter = CardQueryBuilder::default();
    filter.set_name_contains("Opt");
    let mut state = State::new();
    let effects = state.update(Action::Load {
        deck_id: built.deck_profile.id,
        filter,
    });
    let _ = state.update(Action::Loaded {
        ticket: ticket_of(&effects),
        deck: Box::new(built),
    });
    assert_eq!(names(&state), ["Opt"]);
}

#[test]
fn keep_cycles_past_the_card_and_wraps() {
    let mut state = loaded(deck_of(&["Opt", "Shock"]));
    let effects = state.update(Action::Keep);
    assert_eq!(
        effects,
        [Effect::Confirm(Toast::quick(ToastKind::Info, KEPT))]
    );
    assert_eq!(top(&state).as_deref(), Some("Shock"));
    let _ = state.update(Action::Keep);
    assert_eq!(top(&state).as_deref(), Some("Opt"), "the stack cycles");
}

/// The names of the cards the swipe stack draws, from the cursor.
fn drawn(state: &State) -> Vec<String> {
    state
        .window()
        .iter()
        .map(|c| c.scryfall_data.name.clone())
        .collect()
}

#[test]
fn a_pile_ending_on_remove_or_move_deals_the_kept_cards_again() {
    for last in [Action::Remove, Action::Move] {
        let mut state = loaded(deck_of(&["Bolt", "Opt", "Shock"]));
        let _ = state.update(Action::Keep);
        let _ = state.update(Action::Remove);
        let effects = state.update(last.clone());
        assert_eq!(
            drawn(&state),
            ["Bolt"],
            "{last:?}: the kept card comes round again, as after a keep"
        );
        assert_eq!(top(&state).as_deref(), Some("Bolt"), "{last:?}");
        assert_eq!(state.status(), Status::Loaded, "{last:?}");
        assert!(
            !toasts(&effects).iter().any(|t| t.text == NO_CARDS_LEFT),
            "{last:?}: a kept card is left, so the pile hasn't run out"
        );
    }
}

#[test]
fn undo_after_the_pile_wraps_brings_the_last_removal_back_on_top() {
    let mut state = loaded(deck_of(&["Bolt", "Opt"]));
    let _ = state.update(Action::Keep);
    let recorded = swipe_and_land(&mut state, Action::Remove);
    assert_eq!(drawn(&state), ["Bolt"]);
    let _ = undo_with(&mut state, Some(recorded));
    assert_eq!(drawn(&state), ["Opt", "Bolt"], "Opt is back on top");
}

#[test]
fn a_swipe_on_an_empty_stack_does_nothing() {
    let mut state = loaded(deck_of(&[]));
    for action in [Action::Keep, Action::Remove, Action::Move] {
        assert_eq!(state.update(action.clone()), NOTHING, "{action:?}");
    }
}

#[test]
fn remove_drops_the_card_and_records_undo_once_it_lands() {
    let mut built = deck_of(&["Opt", "Shock"]);
    built.entries[0].deck_card.quantity = Quantity::new(3).unwrap();
    let opt = built.entries[0].clone();
    let mut state = loaded(built.clone());

    let effects = state.update(Action::Remove);
    let ticket = ticket_of(&effects);
    assert_eq!(
        effects,
        [
            Effect::DeleteDeckCard {
                ticket,
                deck_id: built.deck_profile.id,
                card_id: opt.card.scryfall_data.id,
            },
            Effect::Confirm(Toast::quick(ToastKind::Success, REMOVED)),
        ]
    );
    assert_eq!(names(&state), ["Shock"]);
    assert_eq!(state.entries().len(), 1, "the entry left with the card");

    assert_eq!(
        state.update(Action::Landed { ticket }),
        [Effect::RecordUndo {
            deck_id: built.deck_profile.id,
            action: UndoAction::Removed {
                entry: Box::new(opt),
                baseline: 3,
            },
        }]
    );
}

#[test]
fn a_late_remove_reply_is_ignored() {
    let built = deck_of(&["Opt"]);
    let mut state = loaded(built.clone());
    let ticket = ticket_of(&state.update(Action::Remove));
    let _ = state.update(Action::Load {
        deck_id: built.deck_profile.id,
        filter: CardQueryBuilder::default(),
    });
    assert_eq!(state.update(Action::Landed { ticket }), NOTHING);
}

#[test]
fn move_toggles_between_main_and_maybeboard() {
    let mut built = deck_of(&["Opt", "Shock", "Duress"]);
    built.entries[1].deck_card.board = Board::Maybeboard;
    built.entries[2].deck_card.board = Board::Sideboard;
    let deck_id = built.deck_profile.id;
    let ids: Vec<Uuid> = built
        .entries
        .iter()
        .map(|e| e.card.scryfall_data.id)
        .collect();
    let mut state = loaded(built);

    for (at, from, to, message) in [
        (2, Board::Sideboard, Board::Maybeboard, MOVED_TO_MAYBEBOARD),
        (1, Board::Maybeboard, Board::Deck, MOVED_TO_MAINBOARD),
        (0, Board::Deck, Board::Maybeboard, MOVED_TO_MAYBEBOARD),
    ] {
        let _ = state.update(Action::PickBoard(filter_of(from)));
        let effects = state.update(Action::Move);
        let ticket = ticket_of(&effects);
        // The Sideboard's one move empties its pile, whose card says so; no toast repeats it.
        let said = Effect::Confirm(Toast::quick(ToastKind::Info, message));
        assert_eq!(
            effects[..2],
            [
                Effect::MoveDeckCard {
                    ticket,
                    deck_id,
                    card_id: ids[at],
                    to,
                },
                said,
            ],
            "card {at}"
        );
        assert_eq!(state.entries()[at].deck_card.board, to);
        let recorded = state.update(Action::Landed { ticket });
        let [
            Effect::RecordUndo {
                action:
                    UndoAction::MovedBoard {
                        card_id,
                        from: left,
                        ..
                    },
                ..
            },
        ] = recorded.as_slice()
        else {
            panic!("a landed move records its undo entry: {recorded:?}");
        };
        assert_eq!((*card_id, *left), (ids[at], from));
    }
    let boards: Vec<Board> = state.entries().iter().map(|e| e.deck_card.board).collect();
    assert_eq!(
        boards,
        [Board::Maybeboard, Board::Deck, Board::Maybeboard],
        "each card moved once"
    );
}

/// The pick that shows a card on `board`.
fn filter_of(board: Board) -> BoardFilter {
    if board.is_maybeboard() {
        BoardFilter::Maybeboard
    } else if board.is_sideboard() {
        BoardFilter::Sideboard
    } else {
        BoardFilter::Deck
    }
}

#[test]
fn removing_a_land_below_the_target_warns() {
    let mut built = deck_of(&["Forest", "Island"]);
    built.deck_profile.land_target = Some(2);
    for entry in &mut built.entries {
        entry.card.scryfall_data.type_line = Some("Basic Land".to_owned());
    }
    let mut state = loaded(built);
    let effects = state.update(Action::Remove);
    assert_eq!(
        toasts(&effects),
        [Toast::new(
            ToastKind::Warning,
            "Below land target (2)",
            NORMAL
        )],
        "the warning stands in for the swipe's own line: one toast per action"
    );
    assert!(
        toasts(&state.update(Action::Remove))
            .iter()
            .all(|toast| toast.kind != ToastKind::Warning),
        "the warning fires once per crossing"
    );
}

#[test]
fn no_land_target_means_no_land_toast() {
    let mut built = deck_of(&["Forest"]);
    built.entries[0].card.scryfall_data.type_line = Some("Basic Land".to_owned());
    let mut state = loaded(built);
    assert!(
        toasts(&state.update(Action::Remove))
            .iter()
            .all(|toast| toast.kind != ToastKind::Warning)
    );
}

#[test]
fn moving_a_card_to_main_can_cross_the_budget() {
    let mut built = deck_of(&["Opt", "Jewel"]);
    built.deck_profile.price_target = Some(10.0);
    built.entries[0].card.scryfall_data.prices.usd = Some("1.00".to_owned());
    built.entries[1].card.scryfall_data.prices.usd = Some("9.50".to_owned());
    built.entries[1].deck_card.board = Board::Maybeboard;
    let mut state = loaded(built);
    let _ = state.update(Action::PickBoard(BoardFilter::Maybeboard));
    let effects = state.update(Action::Move);
    assert_eq!(
        toasts(&effects),
        [Toast::new(
            ToastKind::Warning,
            "Deck at 105% of your $10.00 budget",
            NORMAL
        )],
        "the budget warning outranks the emptied pile's line: one toast per action"
    );
}

#[test]
fn an_emptied_pile_says_why_once() {
    let mut state = loaded(deck_of(&["Opt"]));
    assert_eq!(
        toasts(&state.update(Action::Keep)),
        [Toast::quick(ToastKind::Info, KEPT)],
        "keeping cycles the pile, so it never runs out"
    );
    assert_eq!(
        toasts(&state.update(Action::Remove)),
        [Toast::quick(ToastKind::Success, REMOVED)],
        "the emptied card says Nothing on this board, so no run-out toast repeats it"
    );
    assert_eq!(state.status(), Status::Empty);
    assert_eq!(state.empty_note(), Some(NOTHING_ON_BOARD));
    assert!(
        toasts(&state.update(Action::Remove)).is_empty(),
        "an already empty pile says nothing more"
    );
}

#[test]
fn undo_steps_back_over_a_keep() {
    let mut state = loaded(deck_of(&["Opt", "Shock"]));
    let _ = state.update(Action::Keep);
    assert_eq!(
        state.update(Action::Undo),
        [
            Effect::Enter(Direction::Left),
            Effect::Confirm(Toast::new(ToastKind::Info, UNDID_KEEP, QUICK)),
        ]
    );
    assert_eq!(top(&state).as_deref(), Some("Opt"));
}

#[test]
fn undo_puts_a_removed_card_back() {
    let built = deck_of(&["Opt", "Shock"]);
    let deck_id = built.deck_profile.id;
    let opt = built.entries[0].clone();
    let mut state = loaded(built);
    let recorded = swipe_and_land(&mut state, Action::Remove);

    let effects = state.update(Action::Undo);
    assert_eq!(
        effects,
        [Effect::TakeUndo {
            ticket: ticket_of(&effects),
            deck_id,
            claim: UndoClaim::Removed {
                card_id: opt.card.scryfall_data.id,
            },
        }]
    );
    let effects = state.update(Action::Taken {
        ticket: ticket_of(&effects),
        taken: Some(recorded),
    });
    let ticket = ticket_of(&effects);
    assert_eq!(
        effects,
        [
            Effect::Enter(Direction::Right),
            Effect::RestoreDeckCard {
                ticket,
                deck_id,
                card: Box::new(opt.card.clone()),
                board: Board::Deck,
                quantity: 1,
                mvp_at: None,
                finish: opt.deck_card.finish,
            },
        ]
    );
    assert_eq!(
        top(&state).as_deref(),
        Some("Opt"),
        "the card is back on top"
    );
    assert_eq!(state.entries().len(), 1, "the entry waits for the server");

    assert_eq!(
        state.update(Action::Restored {
            ticket,
            deck_card: Box::new(opt.deck_card.clone()),
        }),
        [Effect::Confirm(Toast::quick(
            ToastKind::Success,
            UNDID_REMOVE
        ))]
    );
    assert!(state.entries().contains(&opt));
}

#[test]
fn undo_at_the_end_of_the_stack_while_the_last_remove_is_out_waits_then_restores() {
    let built = deck_of(&["Opt"]);
    let deck_id = built.deck_profile.id;
    let opt = built.entries[0].clone();
    let mut state = loaded(built);
    let remove = ticket_of(&state.update(Action::Remove));
    assert_eq!(state.status(), Status::Empty);
    assert!(state.can_undo(), "the end of the stack can still undo");

    // The delete has not landed: nothing races it, the card is back at once.
    assert_eq!(
        state.update(Action::Undo),
        [Effect::Enter(Direction::Right)]
    );
    assert_eq!(top(&state).as_deref(), Some("Opt"));
    assert_eq!(
        state.update(Action::Undo),
        [Effect::Toast(Toast::new(
            ToastKind::Info,
            NOTHING_TO_UNDO,
            NORMAL
        ))],
        "the held undo used up the swipe"
    );

    // The delete lands: the restore goes out now, and no undo entry is logged.
    let effects = state.update(Action::Landed { ticket: remove });
    let restore = ticket_of(&effects);
    assert_eq!(
        effects,
        [Effect::RestoreDeckCard {
            ticket: restore,
            deck_id,
            card: Box::new(opt.card.clone()),
            board: Board::Deck,
            quantity: 1,
            mvp_at: None,
            finish: opt.deck_card.finish,
        }]
    );
    assert_eq!(
        state.update(Action::Restored {
            ticket: restore,
            deck_card: Box::new(opt.deck_card.clone()),
        }),
        [Effect::Confirm(Toast::quick(
            ToastKind::Success,
            UNDID_REMOVE
        ))]
    );
    assert!(state.entries().contains(&opt));
}

#[test]
fn removing_a_card_again_while_its_undo_is_held_sends_no_second_delete() {
    let built = deck_of(&["Opt", "Shock"]);
    let deck_id = built.deck_profile.id;
    let opt = built.entries[0].clone();
    let mut state = loaded(built);
    let remove = ticket_of(&state.update(Action::Remove));
    assert_eq!(
        state.update(Action::Undo),
        [Effect::Enter(Direction::Right)]
    );
    assert_eq!(top(&state).as_deref(), Some("Opt"));

    // The first delete is still out, holding the undo: this remove drops it.
    assert_eq!(
        state.update(Action::Remove),
        [Effect::Confirm(Toast::quick(ToastKind::Success, REMOVED))],
        "no second delete goes out"
    );
    assert_eq!(top(&state).as_deref(), Some("Shock"));
    assert!(!state.entries().contains(&opt));

    // The first delete lands as a plain remove: its undo entry is logged,
    // with the board and count the deck held, and no restore goes out.
    let baseline = *opt.deck_card.quantity;
    assert_eq!(
        state.update(Action::Landed { ticket: remove }),
        [Effect::RecordUndo {
            deck_id,
            action: UndoAction::Removed {
                entry: Box::new(opt),
                baseline,
            },
        }]
    );
}

#[test]
fn an_undo_held_on_a_remove_that_fails_puts_the_entry_back_with_no_request() {
    let built = deck_of(&["Opt", "Shock"]);
    let opt = built.entries[0].clone();
    let mut state = loaded(built);
    let remove = ticket_of(&state.update(Action::Remove));
    let _ = state.update(Action::Undo);
    assert_eq!(
        refetched(state.update(Action::Failed { ticket: remove })),
        [Effect::Confirm(Toast::quick(
            ToastKind::Success,
            UNDID_REMOVE
        ))]
    );
    assert!(
        state.entries().contains(&opt),
        "the card never left the deck"
    );
    assert_eq!(top(&state).as_deref(), Some("Opt"));
}

#[test]
fn undo_of_a_remove_the_deck_cards_undo_reversed_sends_nothing() {
    let built = deck_of(&["Opt", "Shock"]);
    let opt = built.entries[0].clone();
    let mut state = loaded(built);
    let ticket = ticket_of(&state.update(Action::Remove));
    let _ = state.update(Action::Landed { ticket });
    // The card is back in the deck and its log entry is gone.
    let undo = ticket_of(&state.update(Action::Undo));
    state.entries.push(opt);
    assert_eq!(
        state.update(Action::Taken {
            ticket: undo,
            taken: None,
        }),
        [Effect::Toast(Toast::quick(
            ToastKind::Info,
            ALREADY_CHANGED
        ))]
    );
    assert_eq!(names(&state), ["Shock"], "the card stays out of the stack");
}

#[test]
fn a_failed_undo_gives_its_entry_back() {
    let built = deck_of(&["Opt", "Shock"]);
    let deck_id = built.deck_profile.id;
    let mut state = loaded(built);
    let recorded = swipe_and_land(&mut state, Action::Remove);
    let ticket = ticket_of(&undo_with(&mut state, Some(recorded.clone())));
    assert_eq!(
        refetched(state.update(Action::Failed { ticket })),
        [Effect::RecordUndo {
            deck_id,
            action: recorded,
        }]
    );
    assert!(
        state
            .entries()
            .iter()
            .all(|e| e.card.scryfall_data.name != "Opt"),
        "the removal still stands"
    );
}

#[test]
fn a_failed_undo_with_no_entry_logs_the_row_it_would_have_put_back() {
    let built = deck_of(&["Opt", "Shock"]);
    let opt = built.entries[0].clone();
    let mut state = loaded(built);
    let _ = swipe_and_land(&mut state, Action::Remove);
    let ticket = ticket_of(&undo_with(&mut state, None));
    assert_eq!(
        refetched(state.update(Action::Failed { ticket })),
        [Effect::RecordUndo {
            deck_id: opt.deck_card.deck_id,
            action: UndoAction::Removed {
                entry: Box::new(opt),
                baseline: 1
            }
        }]
    );
}

#[test]
fn undo_moves_a_card_back() {
    let built = deck_of(&["Opt", "Shock"]);
    let deck_id = built.deck_profile.id;
    let card_id = built.entries[0].card.scryfall_data.id;
    let mut state = loaded(built);
    let recorded = swipe_and_land(&mut state, Action::Move);

    let effects = state.update(Action::Undo);
    assert!(matches!(
        effects.as_slice(),
        [Effect::TakeUndo {
            claim: UndoClaim::MovedBoard {
                from: Board::Deck,
                ..
            },
            ..
        }]
    ));
    let effects = state.update(Action::Taken {
        ticket: ticket_of(&effects),
        taken: Some(recorded),
    });
    let ticket = ticket_of(&effects);
    assert_eq!(
        effects,
        [
            Effect::Enter(Direction::Up),
            Effect::RestoreBoard {
                ticket,
                deck_id,
                card_id,
                board: Board::Deck,
            },
        ]
    );
    assert_eq!(top(&state).as_deref(), Some("Opt"));
    assert_eq!(
        state.update(Action::Landed { ticket }),
        [Effect::Confirm(Toast::quick(
            ToastKind::Success,
            UNDID_MOVE
        ))]
    );
    assert_eq!(state.entries()[0].deck_card.board, Board::Deck);
}

#[test]
fn undo_of_a_move_already_moved_back_sends_nothing() {
    let mut state = loaded(deck_of(&["Opt", "Shock"]));
    let _ = swipe_and_land(&mut state, Action::Move);
    state.entries[0].deck_card.board = Board::Deck;
    assert_eq!(
        undo_with(&mut state, None),
        [Effect::Toast(Toast::quick(
            ToastKind::Info,
            ALREADY_CHANGED
        ))]
    );
}

#[test]
fn a_late_undo_reply_is_ignored() {
    let built = deck_of(&["Opt"]);
    let mut state = loaded(built.clone());
    let recorded = swipe_and_land(&mut state, Action::Remove);
    let ticket = ticket_of(&undo_with(&mut state, Some(recorded)));
    let _ = state.update(Action::Load {
        deck_id: built.deck_profile.id,
        filter: CardQueryBuilder::default(),
    });
    assert_eq!(
        state.update(Action::Restored {
            ticket,
            deck_card: Box::new(built.entries[0].deck_card.clone()),
        }),
        NOTHING
    );
    assert_eq!(state.update(Action::Failed { ticket }), NOTHING);
}

#[test]
fn a_late_answer_to_a_claim_is_ignored() {
    let built = deck_of(&["Opt"]);
    let mut state = loaded(built.clone());
    let _ = swipe_and_land(&mut state, Action::Remove);
    let ticket = ticket_of(&state.update(Action::Undo));
    let _ = state.update(Action::Load {
        deck_id: built.deck_profile.id,
        filter: CardQueryBuilder::default(),
    });
    assert_eq!(
        state.update(Action::Taken {
            ticket,
            taken: None
        }),
        NOTHING
    );
}

#[test]
fn refresh_rewinds_and_forgets_the_swipes() {
    let mut state = loaded(deck_of(&["Opt", "Shock"]));
    let _ = state.update(Action::Keep);
    assert_eq!(
        state.update(Action::Refresh),
        [Effect::Toast(Toast::quick(
            ToastKind::Info,
            STACK_REFRESHED
        ))]
    );
    assert_eq!(state.index(), 0);
    assert_eq!(
        state.update(Action::Undo),
        [Effect::Toast(Toast::normal(
            ToastKind::Info,
            NOTHING_TO_UNDO
        ))],
        "refresh drops the history"
    );
}

#[test]
fn refresh_on_a_random_sort_deals_again() {
    let mut state = loaded(deck_of(&["Opt", "Shock", "Duress"]));
    let mut random = CardQueryBuilder::default();
    random.set_sort(CardSortKey::Random);
    let _ = state.update(Action::Filter(random));
    let _ = state.update(Action::Remove);
    let _ = state.update(Action::Refresh);
    assert_eq!(state.cards().len(), 2, "the dealt stack holds what is left");
}

#[test]
fn back_goes_where_the_user_came_from() {
    let mut state = State::new();
    assert_eq!(
        state.update(Action::Back),
        [Effect::Navigate(Destination::Previous)]
    );
}

#[test]
fn a_claim_matches_only_its_own_entry() {
    let opt = deck_of(&["Opt"]).entries.remove(0);
    let id = opt.card.scryfall_data.id;
    let removed = UndoAction::Removed {
        entry: Box::new(opt),
        baseline: 1,
    };
    let moved = UndoAction::MovedBoard {
        card_id: id,
        card_name: "Opt".to_owned(),
        from: Board::Deck,
        starred: None,
    };
    assert!(UndoClaim::Removed { card_id: id }.matches(&removed));
    assert!(!UndoClaim::Removed { card_id: id }.matches(&moved));
    assert!(
        !UndoClaim::Removed {
            card_id: Uuid::new_v4()
        }
        .matches(&removed)
    );
    assert!(
        UndoClaim::MovedBoard {
            card_id: id,
            from: Board::Deck
        }
        .matches(&moved)
    );
    assert!(
        !UndoClaim::MovedBoard {
            card_id: id,
            from: Board::Maybeboard
        }
        .matches(&moved)
    );
}

#[test]
fn the_requests_put_the_card_back_where_it_was() {
    let opt = card("Opt");
    let on_side = restore_request(&opt, Board::Sideboard, 3, None, CardFinish::Nonfoil);
    assert_eq!(
        (on_side.quantity, on_side.board.as_deref()),
        (3, Some("sideboard")),
        "all removed copies come back on their old board"
    );
    assert_eq!(
        restore_request(&opt, Board::Deck, 2, None, CardFinish::Nonfoil).board,
        None,
        "the main deck is the server default"
    );
    assert_eq!(
        board_request(Board::Maybeboard).board,
        Patch::Set(Some("maybeboard".to_owned()))
    );
}

#[test]
fn undo_puts_a_removed_card_back_with_its_star_and_finish() {
    let mut built = deck_of(&["Opt", "Shock"]);
    let starred_at: chrono::DateTime<chrono::Utc> = "2026-01-02T03:04:05Z".parse().unwrap();
    built.entries[0].deck_card.mvp_at = Some(starred_at);
    built.entries[0].deck_card.finish = CardFinish::Foil;
    built.entries[0].deck_card.quantity = Quantity::new(2).unwrap();
    let opt = built.entries[0].clone();
    let mut state = loaded(built);
    let recorded = swipe_and_land(&mut state, Action::Remove);

    let effects = state.update(Action::Undo);
    let effects = state.update(Action::Taken {
        ticket: ticket_of(&effects),
        taken: Some(recorded),
    });
    let Some(Effect::RestoreDeckCard {
        card,
        board,
        quantity,
        mvp_at,
        finish,
        ..
    }) = effects.last()
    else {
        panic!("undo restores the card: {effects:?}");
    };
    assert_eq!(
        (card.scryfall_data.id, *board, *quantity, *mvp_at),
        (opt.card.scryfall_data.id, Board::Deck, 2, Some(starred_at))
    );
    let request = restore_request(card, *board, *quantity, *mvp_at, *finish);
    assert_eq!(
        (request.mvp_at, request.finish),
        (Some(starred_at), Some(CardFinish::Foil)),
        "the create restores the star and the copy's finish"
    );
}

#[test]
fn undo_puts_back_a_copy_stored_nonfoil_on_a_foil_only_printing_as_foil() {
    let mut built = deck_of(&["Sliver Hive", "Shock"]);
    built.entries[0].card.scryfall_data.finishes = vec!["foil".to_owned()];
    built.entries[0].deck_card.finish = CardFinish::Nonfoil;
    let mut state = loaded(built);
    let recorded = swipe_and_land(&mut state, Action::Remove);

    let effects = state.update(Action::Undo);
    let effects = state.update(Action::Taken {
        ticket: ticket_of(&effects),
        taken: Some(recorded),
    });
    let Some(Effect::RestoreDeckCard { finish, .. }) = effects.last() else {
        panic!("undo restores the card: {effects:?}");
    };
    assert_eq!(
        *finish,
        CardFinish::Foil,
        "the re-add asks for the finish the row shows, which the printing is sold in"
    );
}

#[test]
fn a_starred_card_swiped_to_the_maybeboard_gets_its_star_back_on_undo() {
    let mut built = deck_of(&["Adriana", "Shock"]);
    let starred_at: DateTime<Utc> = "2026-01-02T03:04:05Z".parse().unwrap();
    built.entries[0].deck_card.mvp_at = Some(starred_at);
    let deck_id = built.deck_profile.id;
    let card_id = built.entries[0].card.scryfall_data.id;
    let mut state = loaded(built);

    let recorded = swipe_and_land(&mut state, Action::Move);
    assert!(
        matches!(recorded, UndoAction::MovedBoard { starred: Some(at), .. } if at == starred_at),
        "the deck's undo log keeps the star the move dropped: {recorded:?}"
    );
    assert_eq!(
        state.entries()[0].deck_card.mvp_at,
        None,
        "off the main board it is unstarred, as the server has it"
    );

    let effects = state.update(Action::Undo);
    let effects = state.update(Action::Taken {
        ticket: ticket_of(&effects),
        taken: Some(recorded),
    });
    let ticket = ticket_of(&effects);
    assert!(
        matches!(
            effects.as_slice(),
            [
                _,
                Effect::RestoreBoard {
                    board: Board::Deck,
                    ..
                }
            ]
        ),
        "the move back goes alone: {effects:?}"
    );
    let landed = state.update(Action::Landed { ticket });
    let Some(Effect::RestoreStar {
        ticket: star,
        deck_id: d,
        card_id: c,
    }) = landed
        .iter()
        .find(|e| matches!(e, Effect::RestoreStar { .. }))
        .cloned()
    else {
        panic!("once it is back, the star follows: {landed:?}");
    };
    assert_eq!((d, c), (deck_id, card_id));
    let _ = state.update(Action::Landed { ticket: star });
    assert_eq!(state.entries()[0].deck_card.board, Board::Deck);
    assert_eq!(state.entries()[0].deck_card.mvp_at, Some(starred_at));
}

#[test]
fn a_refused_star_leaves_the_undone_move_standing_unstarred() {
    let mut built = deck_of(&["Adriana", "Shock"]);
    built.entries[0].deck_card.mvp_at = Some(Utc::now());
    let mut state = loaded(built);
    let recorded = swipe_and_land(&mut state, Action::Move);
    let effects = state.update(Action::Undo);
    let effects = state.update(Action::Taken {
        ticket: ticket_of(&effects),
        taken: Some(recorded),
    });
    let landed = state.update(Action::Landed {
        ticket: ticket_of(&effects),
    });
    let Some(Effect::RestoreStar { ticket: star, .. }) = landed
        .iter()
        .find(|e| matches!(e, Effect::RestoreStar { .. }))
        .cloned()
    else {
        panic!("{landed:?}");
    };
    let _ = state.update(Action::Failed { ticket: star });
    assert_eq!(
        state.entries()[0].deck_card.board,
        Board::Deck,
        "the move back stands"
    );
    assert_eq!(state.entries()[0].deck_card.mvp_at, None);
}

#[test]
fn a_filter_that_matches_nothing_says_so_in_place_of_the_card() {
    let mut state = loaded(deck_of(&["Shock", "Opt"]));
    assert_eq!(state.empty_note(), None, "cards show");
    let mut nothing = CardQueryBuilder::default();
    nothing.set_name_contains("zzqx");
    let _ = state.update(Action::Filter(nothing));
    assert_eq!(state.status(), Status::Empty);
    assert_eq!(state.empty_note(), Some(NO_MATCHES));
    let _ = state.update(Action::Filter(CardQueryBuilder::default()));
    assert_eq!(
        state.empty_note(),
        None,
        "the filter cleared, the cards show"
    );
}

#[test]
fn a_board_emptied_by_swipes_says_it_is_empty_not_that_the_filter_hides_it() {
    let mut state = loaded(deck_of(&["Opt"]));
    let mut opt = CardQueryBuilder::default();
    opt.set_name_contains("Opt");
    let _ = state.update(Action::Filter(opt));
    let _ = swipe_and_land(&mut state, Action::Remove);
    assert_eq!(state.status(), Status::Empty);
    assert_eq!(
        state.empty_note(),
        Some(NOTHING_ON_BOARD),
        "the board is empty, not the filter's pick"
    );
}

#[test]
fn a_board_with_nothing_on_it_says_so_in_place_of_the_card() {
    let mut state = loaded(deck_of(&["Shock", "Opt"]));
    let _ = state.update(Action::PickBoard(BoardFilter::Sideboard));
    assert_eq!(state.status(), Status::Empty);
    assert_eq!(state.empty_note(), Some(NOTHING_ON_BOARD));
    let mut nothing = CardQueryBuilder::default();
    nothing.set_name_contains("zzqx");
    let _ = state.update(Action::Filter(nothing));
    assert_eq!(
        state.empty_note(),
        Some(NOTHING_ON_BOARD),
        "an empty board says so, filter or not"
    );
    assert_eq!(NOTHING_ON_BOARD, "Nothing on this board");
}

/// Whether the deck's entry for `card_id` is flagged.
fn entry_flagged(state: &State, card_id: Uuid) -> bool {
    state
        .entries
        .iter()
        .any(|e| e.card.scryfall_data.id == card_id && e.deck_card.flagged)
}

/// The deck card the server creates for an undone remove: unflagged, as a create always is.
fn created_unflagged(entry: &DeckEntry) -> DeckCard {
    let mut deck_card = entry.deck_card.clone();
    deck_card.flagged = false;
    deck_card
}

#[test]
fn undo_puts_a_removed_card_back_with_its_flag() {
    let mut built = deck_of(&["Opt", "Shock"]);
    built.entries[0].deck_card.flagged = true;
    let opt = built.entries[0].clone();
    let card_id = opt.card.scryfall_data.id;
    let mut state = loaded(built);
    let recorded = swipe_and_land(&mut state, Action::Remove);

    let effects = undo_with(&mut state, Some(recorded));
    let restore = ticket_of(&effects);
    let effects = state.update(Action::Restored {
        ticket: restore,
        deck_card: Box::new(created_unflagged(&opt)),
    });
    let Some(Effect::RestoreFlag {
        ticket,
        card_id: flagged,
        ..
    }) = effects
        .iter()
        .find(|e| matches!(e, Effect::RestoreFlag { .. }))
    else {
        panic!("the flag follows the create: {effects:?}");
    };
    assert_eq!(*flagged, card_id);
    assert!(entry_flagged(&state, card_id), "flagged at once");
    assert_eq!(state.update(Action::Landed { ticket: *ticket }), Vec::new());
    assert!(
        entry_flagged(&state, card_id),
        "and once the server takes it"
    );
}

#[test]
fn a_refused_flag_leaves_the_card_as_the_server_holds_it() {
    let mut built = deck_of(&["Opt", "Shock"]);
    built.entries[0].deck_card.flagged = true;
    let opt = built.entries[0].clone();
    let card_id = opt.card.scryfall_data.id;
    let mut server = built.clone();
    server.entries[0].deck_card = created_unflagged(&opt);
    let mut state = loaded(built);
    let recorded = swipe_and_land(&mut state, Action::Remove);
    let effects = undo_with(&mut state, Some(recorded));
    let effects = state.update(Action::Restored {
        ticket: ticket_of(&effects),
        deck_card: Box::new(created_unflagged(&opt)),
    });
    let Some(Effect::RestoreFlag { ticket, .. }) = effects
        .iter()
        .find(|e| matches!(e, Effect::RestoreFlag { .. }))
    else {
        panic!("{effects:?}");
    };
    let effects = state.update(Action::Failed { ticket: *ticket });
    assert_eq!(resync(&mut state, &effects, server), NOTHING);
    assert!(state.entry(card_id).is_some(), "the card stays back");
    assert!(
        !entry_flagged(&state, card_id),
        "unflagged, as the server holds it"
    );
}

#[test]
fn an_undo_held_on_its_delete_puts_the_flag_back_too() {
    let mut built = deck_of(&["Opt", "Shock"]);
    built.entries[0].deck_card.flagged = true;
    let opt = built.entries[0].clone();
    let card_id = opt.card.scryfall_data.id;
    let mut state = loaded(built);
    let delete = ticket_of(&state.update(Action::Remove));
    let _ = state.update(Action::Undo);
    let effects = state.update(Action::Landed { ticket: delete });
    let effects = state.update(Action::Restored {
        ticket: ticket_of(&effects),
        deck_card: Box::new(created_unflagged(&opt)),
    });
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::RestoreFlag { card_id: id, .. } if *id == card_id)),
        "{effects:?}"
    );
    assert!(entry_flagged(&state, card_id));
}

#[test]
fn undo_of_an_unflagged_remove_sends_no_flag() {
    let built = deck_of(&["Opt", "Shock"]);
    let opt = built.entries[0].clone();
    let mut state = loaded(built);
    let recorded = swipe_and_land(&mut state, Action::Remove);
    let effects = undo_with(&mut state, Some(recorded));
    let effects = state.update(Action::Restored {
        ticket: ticket_of(&effects),
        deck_card: Box::new(opt.deck_card),
    });
    assert!(
        !effects
            .iter()
            .any(|e| matches!(e, Effect::RestoreFlag { .. })),
        "{effects:?}"
    );
}

/// Leaving and coming back resumes: the card left on top, the board, and the swipes to undo,
/// a removed card gone from the refetched deck staying gone.
#[test]
fn coming_back_resumes_where_it_was_left() {
    let first = deck_of(&["a", "b", "c", "d"]);
    let mut state = loaded(first.clone());
    let _ = state.update(Action::Keep);
    let removed = swipe_and_land(&mut state, Action::Remove);
    assert_eq!(top(&state), Some("c".into()));
    let parked = state.parked().expect("two swipes park");

    // Back again: the deck comes from the server without b.
    let mut built = first;
    built.entries.retain(|e| e.card.scryfall_data.name != "b");
    let (mut back, ticket) = loading(&built.deck_profile);
    let _ = back.update(Action::Resume(Box::new(parked.clone())));
    assert_eq!(
        back.parked(),
        Some(parked),
        "still waiting, the place holds"
    );
    let _ = back.update(Action::Loaded {
        ticket,
        deck: Box::new(built),
    });
    assert_eq!(top(&back), Some("c".into()));
    assert_eq!(names(&back), ["a", "c", "d"]);
    assert!(back.can_undo());

    // The remove undoes through the undo log, then the keep steps back onto a.
    let effects = undo_with(&mut back, Some(removed));
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::RestoreDeckCard { .. })),
        "{effects:?}"
    );
    assert_eq!(top(&back), Some("b".into()));
    let _ = back.update(Action::Undo);
    assert_eq!(top(&back), Some("a".into()));
    assert!(!back.can_undo());
}

/// Another filter handed in before the deck lands makes the parked place stale: the deck deals
/// from its first card under the new filter, with nothing to undo, and nothing old parks again.
#[test]
fn another_filter_before_the_deck_lands_drops_the_parked_place() {
    let first = deck_of(&["a", "b", "c"]);
    let mut state = loaded(first.clone());
    let _ = state.update(Action::Keep);
    let parked = state.parked().expect("a swipe parks");
    let (mut back, ticket) = loading(&first.deck_profile);
    let _ = back.update(Action::Resume(Box::new(parked.clone())));
    let mut narrowed = CardQueryBuilder::default();
    narrowed.set_name_contains("c");
    let _ = back.update(Action::Filter(narrowed));
    assert_ne!(
        back.parked(),
        Some(parked),
        "the stale place doesn't park again"
    );
    let _ = back.update(Action::Loaded {
        ticket,
        deck: Box::new(first),
    });
    assert_eq!(top(&back), Some("c".into()), "dealt under the new filter");
    assert!(!back.can_undo(), "no swipes from the old place to undo");
}

/// The board picked rides along with the place.
#[test]
fn coming_back_keeps_the_board() {
    let mut first = deck_of(&["a", "b"]);
    for entry in &mut first.entries {
        entry.deck_card.board = Board::Sideboard;
    }
    let mut state = loaded(first.clone());
    let _ = state.update(Action::PickBoard(BoardFilter::Sideboard));
    let _ = state.update(Action::Keep);
    let parked = state.parked().expect("a swipe parks");
    let built = first;
    let (mut back, ticket) = loading(&built.deck_profile);
    let _ = back.update(Action::Resume(Box::new(parked)));
    let _ = back.update(Action::Loaded {
        ticket,
        deck: Box::new(built),
    });
    assert_eq!(back.board(), BoardFilter::Sideboard);
    assert_eq!(top(&back), Some("b".into()));
}

/// The app hands the filter in again once the deck lands; the same filter keeps the card on
/// top, so a resumed place survives it, and another filter still deals from the first card.
#[test]
fn the_same_filter_again_keeps_the_card_on_top() {
    let mut state = loaded(deck_of(&["a", "b", "c"]));
    let _ = state.update(Action::Keep);
    let _ = state.update(Action::Filter(CardQueryBuilder::default()));
    assert_eq!(top(&state), Some("b".into()));
    assert!(state.can_undo());

    let mut narrowed = CardQueryBuilder::default();
    narrowed.set_name_contains("c");
    let _ = state.update(Action::Filter(narrowed));
    assert_eq!(top(&state), Some("c".into()));
    let _ = state.update(Action::Filter(CardQueryBuilder::default()));
    assert_eq!(
        top(&state),
        Some("a".into()),
        "a filter change deals from the first"
    );
}

#[test]
fn the_deck_drawer_shows_once_the_deck_is_in_and_follows_a_removal() {
    let built = deck_of(&["Bolt", "Opt"]);
    let (state, _) = loading(&built.deck_profile);
    assert_eq!(state.drawer(), None, "nothing to show while it loads");
    let mut state = loaded(built);
    let drawer = state.drawer().expect("the deck is in");
    assert_eq!(drawer.verb, crate::deck::drawer::Verb::RemoveFrom);
    assert_eq!(drawer.name, "Trim");
    assert_eq!(drawer.targets.first().map(String::as_str), Some("2 cards"));
    let _ = swipe_and_land(&mut state, Action::Remove);
    let after = state.drawer().expect("still in");
    assert_eq!(after.targets.first().map(String::as_str), Some("1 card"));
}

#[test]
fn the_next_card_is_under_the_top_and_wraps_round() {
    let mut state = loaded(deck_of(&["Bolt", "Opt"]));
    let first = top(&state);
    let under = state.next().map(|c| c.scryfall_data.name.clone());
    assert_ne!(under, first, "the next card is the other one");
    let _ = state.update(Action::Keep);
    assert_eq!(top(&state), under);
    assert_eq!(
        state.next().map(|c| c.scryfall_data.name.clone()),
        first,
        "it wraps"
    );
}

#[test]
fn removing_a_card_again_while_its_restore_is_out_keeps_it_gone_with_its_own_row() {
    let mut built = deck_of(&["Opt", "Shock"]);
    built.entries[0].deck_card.quantity = Quantity::new(2).unwrap();
    let opt = built.entries[0].clone();
    let mut state = loaded(built);
    let recorded = swipe_and_land(&mut state, Action::Remove);
    let restore = ticket_of(&undo_with(&mut state, Some(recorded)));
    assert_eq!(top(&state).as_deref(), Some("Opt"));

    // Removed again before the restore answers.
    let again = ticket_of(&state.update(Action::Remove));
    assert_eq!(
        state.update(Action::Restored {
            ticket: restore,
            deck_card: Box::new(opt.deck_card.clone()),
        }),
        NOTHING,
        "the restore answers for a card already on its way out again"
    );
    assert!(
        !state.entries().contains(&opt),
        "the card stays out of the deck"
    );
    assert_eq!(names(&state), ["Shock"], "and out of the stack");

    // The second delete lands with the restored row, both copies, for the deck page's undo.
    let logged = match state.update(Action::Landed { ticket: again }).as_slice() {
        [Effect::RecordUndo { action, .. }] => action.clone(),
        other => panic!("the second remove records its row: {other:?}"),
    };
    assert_eq!(
        logged,
        UndoAction::Removed {
            entry: Box::new(opt),
            baseline: 2,
        }
    );

    // Its undo puts both copies back, as the first one did.
    let effects = undo_with(&mut state, Some(logged));
    assert!(
        effects.iter().any(|e| matches!(
            e,
            Effect::RestoreDeckCard {
                quantity: 2,
                board: Board::Deck,
                ..
            }
        )),
        "{effects:?}"
    );
}

#[test]
fn only_what_settles_a_landed_write_outlives_the_screen() {
    let mut state = loaded(deck_of(&["Opt", "Shock"]));
    let effects = state.update(Action::Remove);
    assert!(effects.iter().all(|e| !e.outlives_screen()), "{effects:?}");
    let landed = state.update(Action::Landed {
        ticket: ticket_of(&effects),
    });
    assert!(
        matches!(landed.as_slice(), [e @ Effect::RecordUndo { .. }] if e.outlives_screen()),
        "{landed:?}"
    );
}

#[test]
fn an_undone_remove_names_the_tally_to_take_back() {
    let built = deck_of(&["Opt", "Shock"]);
    let deck_id = built.deck_profile.id;
    let oracle = built.entries[0].card.scryfall_data.oracle_id;
    let mut state = loaded(built);
    let _ = state.update(Action::Remove);
    assert_eq!(
        state.update(Action::Undo),
        [Effect::Enter(Direction::Right)]
    );
    assert_eq!(
        state.undone_removal(Direction::Right),
        Some((deck_id, oracle))
    );
    assert_eq!(
        state.undone_removal(Direction::Up),
        None,
        "a move has no removal tally"
    );
}

/// A deck with three cards on each board, the first letter naming the board.
fn boards_deck() -> Deck {
    let mut built = deck_of(&["m1", "m2", "m3", "b1", "b2", "b3", "s1", "s2", "s3"]);
    for (at, entry) in built.entries.iter_mut().enumerate() {
        entry.deck_card.board = match at {
            0..=2 => Board::Deck,
            3..=5 => Board::Maybeboard,
            _ => Board::Sideboard,
        };
    }
    built
}

/// Answers an undo's own write in `effects`: the restore of a removed card, or its move back.
fn land_undo(state: &mut State, effects: &[Effect], row: &DeckCard) {
    let ticket = ticket_of(effects);
    let _ = state.update(
        if effects
            .iter()
            .any(|e| matches!(e, Effect::RestoreDeckCard { .. }))
        {
            Action::Restored {
                ticket,
                deck_card: Box::new(row.clone()),
            }
        } else {
            Action::Landed { ticket }
        },
    );
}

/// Every swipe on every board, undone from every other: the pile on screen keeps its cards and its
/// top card, less one that is leaving it, and the card is back on the board it left.
#[test]
fn an_undo_from_another_board_leaves_its_pile_alone() {
    for (from, on) in BoardFilter::ALL
        .into_iter()
        .flat_map(|from| BoardFilter::ALL.map(|on| (from, on)))
        .filter(|(from, on)| from != on)
    {
        for (swipe, landed_first) in [
            (Action::Remove, true),
            (Action::Remove, false),
            (Action::Move, true),
        ] {
            let case = format!("{swipe:?} on {from:?}, undone on {on:?}, landed {landed_first}");
            let mut state = loaded(boards_deck());
            let _ = state.update(Action::PickBoard(on));
            let pile = names(&state);
            let _ = state.update(Action::PickBoard(from));
            let own = names(&state);
            let row = state.entries.iter().find(|e| from.holds(e.deck_card.board));
            let row = row.unwrap().deck_card.clone();
            let effects = if landed_first {
                let logged = swipe_and_land(&mut state, swipe);
                let _ = state.update(Action::PickBoard(on));
                undo_with(&mut state, Some(logged))
            } else {
                let delete = ticket_of(&state.update(swipe));
                let _ = state.update(Action::PickBoard(on));
                assert_eq!(state.update(Action::Undo), NOTHING, "{case}");
                state.update(Action::Landed { ticket: delete })
            };
            assert!(
                !effects.iter().any(|e| matches!(e, Effect::Enter(_))),
                "{case}: nothing enters this pile: {effects:?}"
            );
            assert_eq!(names(&state), pile, "{case}");
            assert_eq!(top(&state), pile.first().cloned(), "{case}");
            land_undo(&mut state, &effects, &row);
            assert_eq!(names(&state), pile, "{case}: once it lands");
            let _ = state.update(Action::PickBoard(from));
            let mut back = names(&state);
            back.sort();
            assert_eq!(back, own, "{case}: back where it came from");
        }
    }
}

/// Two cards swiped off the same board and undone from another come back on top of their own pile,
/// the last undone first, as they do when undone with that pile on screen.
#[test]
fn cards_undone_from_another_board_are_on_top_of_their_own() {
    for (from, on) in BoardFilter::ALL
        .into_iter()
        .flat_map(|from| BoardFilter::ALL.map(|on| (from, on)))
        .filter(|(from, on)| from != on)
    {
        for swipe in [Action::Remove, Action::Move] {
            let case = format!("{swipe:?} on {from:?}, undone on {on:?}");
            let mut state = loaded(boards_deck());
            let _ = state.update(Action::PickBoard(from));
            let own = names(&state);
            let _ = state.update(Action::Keep);
            let mut swiped = Vec::new();
            for _ in 0..2 {
                let id = state.current().unwrap().scryfall_data.id;
                let row = state.entry(id).unwrap().deck_card.clone();
                swiped.push((swipe_and_land(&mut state, swipe.clone()), row));
            }
            let _ = state.update(Action::PickBoard(on));
            while let Some((logged, row)) = swiped.pop() {
                let effects = undo_with(&mut state, Some(logged));
                land_undo(&mut state, &effects, &row);
            }
            let _ = state.update(Action::PickBoard(from));
            let want = [own[1].clone(), own[2].clone(), own[0].clone()];
            assert_eq!(names(&state), want, "{case}");
            assert_eq!(top(&state).as_ref(), want.first(), "{case}");
            let _ = state.update(Action::PickBoard(on));
            let _ = state.update(Action::PickBoard(from));
            let mut dealt = names(&state);
            dealt.sort();
            assert_eq!(dealt, own, "{case}: dealt once each after another trip");
        }
    }
}

/// Two cards swiped and undone on their own board are still on top of it after a look at another
/// board, and after a second look, until they are swiped again.
#[test]
fn cards_undone_on_their_own_board_stay_on_top_after_a_look_at_another() {
    for (from, on) in BoardFilter::ALL
        .into_iter()
        .flat_map(|from| BoardFilter::ALL.map(|on| (from, on)))
        .filter(|(from, on)| from != on)
    {
        for swipe in [Action::Remove, Action::Move, Action::Keep] {
            let case = format!("{swipe:?} on {from:?}, a look at {on:?}");
            let mut state = loaded(boards_deck());
            let _ = state.update(Action::PickBoard(from));
            let own = names(&state);
            let _ = state.update(Action::Keep);
            if swipe == Action::Keep {
                let _ = state.update(Action::Keep);
                let _ = state.update(Action::Undo);
            } else {
                let id = state.current().unwrap().scryfall_data.id;
                let row = state.entry(id).unwrap().deck_card.clone();
                let logged = swipe_and_land(&mut state, swipe);
                let effects = undo_with(&mut state, Some(logged));
                land_undo(&mut state, &effects, &row);
            }
            assert_eq!(top(&state).as_ref(), own.get(1), "{case}: undone");
            for look in 1..=2 {
                let _ = state.update(Action::PickBoard(on));
                let _ = state.update(Action::PickBoard(from));
                assert_eq!(top(&state).as_ref(), own.get(1), "{case}: look {look}");
                let mut dealt = names(&state);
                dealt.sort();
                assert_eq!(dealt, own, "{case}: dealt once each");
            }
            let _ = state.update(Action::Keep);
            let _ = state.update(Action::PickBoard(on));
            let _ = state.update(Action::PickBoard(from));
            assert_eq!(top(&state).as_ref(), own.first(), "{case}: swiped again");
        }
    }
}

/// Refresh and another filter start the pile over, so a card undone before them is no longer first.
#[test]
fn a_pile_started_over_forgets_the_cards_undone_on_it() {
    let mut filter = CardQueryBuilder::default();
    filter.set_name_contains("m");
    for start_over in [Action::Refresh, Action::Filter(filter)] {
        let mut state = loaded(boards_deck());
        let _ = state.update(Action::Keep);
        let _ = state.update(Action::Keep);
        let _ = state.update(Action::Undo);
        let _ = state.update(start_over.clone());
        let _ = state.update(Action::PickBoard(BoardFilter::Sideboard));
        let _ = state.update(Action::PickBoard(BoardFilter::Deck));
        assert_eq!(top(&state).as_deref(), Some("m1"), "{start_over:?}");
    }
}

/// The app sends the filter again with every board picked. Cards undone from another board keep
/// their order over it: the last undone on top, the first undone second, removed or moved.
#[test]
fn the_same_filter_again_keeps_undone_cards_on_top() {
    for swipe in [Action::Remove, Action::Move] {
        let mut state = loaded(boards_deck());
        let own = names(&state);
        let mut swiped = Vec::new();
        for _ in 0..2 {
            let id = state.current().unwrap().scryfall_data.id;
            let row = state.entry(id).unwrap().deck_card.clone();
            swiped.push((swipe_and_land(&mut state, swipe.clone()), row));
        }
        let pick = |state: &mut State, board| {
            let _ = state.update(Action::PickBoard(board));
            let _ = state.update(Action::Filter(CardQueryBuilder::default()));
        };
        pick(&mut state, BoardFilter::Maybeboard);
        while let Some((logged, row)) = swiped.pop() {
            let effects = undo_with(&mut state, Some(logged));
            land_undo(&mut state, &effects, &row);
        }
        pick(&mut state, BoardFilter::Deck);
        let mut dealt = Vec::new();
        for _ in 0..own.len() {
            dealt.extend(top(&state));
            let _ = state.update(Action::Keep);
        }
        assert_eq!(dealt, own, "{swipe:?}");
    }
}

#[test]
fn a_board_picked_while_an_undo_is_out_ends_with_the_card_where_it_belongs() {
    for swipe in [Action::Remove, Action::Move] {
        for end in [BoardFilter::Deck, BoardFilter::Maybeboard] {
            let mut state = loaded(boards_deck());
            let row = state.entries[0].deck_card.clone();
            let logged = swipe_and_land(&mut state, swipe.clone());
            let _ = state.update(Action::PickBoard(BoardFilter::Sideboard));
            let effects = undo_with(&mut state, Some(logged));
            let _ = state.update(Action::PickBoard(end));
            let first = top(&state);
            land_undo(&mut state, &effects, &row);
            let mut shown = names(&state);
            shown.sort();
            let want = if end == BoardFilter::Deck {
                ["m1", "m2", "m3"]
            } else {
                ["b1", "b2", "b3"]
            };
            assert_eq!(shown, want, "{swipe:?}, {end:?}");
            if first.as_deref() != Some("m1") {
                assert_eq!(top(&state), first, "the top card stays: {swipe:?}, {end:?}");
            }
        }
    }
}

#[test]
fn undoing_a_keep_steps_back_only_the_pile_it_was_made_on() {
    let mut state = loaded(boards_deck());
    let _ = state.update(Action::Keep);
    let _ = state.update(Action::PickBoard(BoardFilter::Maybeboard));
    let _ = state.update(Action::Keep);
    assert_eq!(top(&state).as_deref(), Some("b2"));
    let effects = state.update(Action::Undo);
    assert!(matches!(effects.first(), Some(Effect::Enter(_))));
    assert_eq!(
        top(&state).as_deref(),
        Some("b1"),
        "its own pile steps back"
    );
    let effects = state.update(Action::Undo);
    assert_eq!(
        effects,
        [Effect::Confirm(Toast::quick(ToastKind::Info, UNDID_KEEP))]
    );
    assert_eq!(
        top(&state).as_deref(),
        Some("b1"),
        "Main's keep moves nothing"
    );
    assert!(!state.can_undo());
}

/// Keeps on Main, a look at every other board and back, then the undos: each puts the card it
/// kept on top, the last kept first.
#[test]
fn an_undone_keep_is_on_top_after_a_trip_to_another_board() {
    for on in [BoardFilter::Maybeboard, BoardFilter::Sideboard] {
        for keeps in 1..=3 {
            let mut state = loaded(boards_deck());
            let mut kept = Vec::new();
            for _ in 0..keeps {
                kept.extend(top(&state));
                let _ = state.update(Action::Keep);
            }
            let _ = state.update(Action::PickBoard(on));
            let _ = state.update(Action::PickBoard(BoardFilter::Deck));
            while let Some(want) = kept.pop() {
                let effects = state.update(Action::Undo);
                assert_eq!(
                    effects.first(),
                    Some(&Effect::Enter(Direction::Left)),
                    "{on:?}"
                );
                assert_eq!(top(&state), Some(want), "{keeps} kept, over {on:?}");
            }
            assert!(!state.can_undo());
        }
    }
}

/// A keep undone from another board: that board's pile stays, and the card is on top of its own.
#[test]
fn a_keep_undone_from_another_board_is_on_top_of_its_own() {
    let mut state = loaded(boards_deck());
    let own = names(&state);
    let _ = state.update(Action::Keep);
    let kept = top(&state);
    let _ = state.update(Action::Keep);
    let _ = state.update(Action::PickBoard(BoardFilter::Maybeboard));
    let pile = names(&state);
    let _ = state.update(Action::Undo);
    assert_eq!(names(&state), pile);
    assert_eq!(top(&state), pile.first().cloned());
    let _ = state.update(Action::PickBoard(BoardFilter::Deck));
    assert_eq!(top(&state), kept);
    let mut dealt = names(&state);
    dealt.sort();
    assert_eq!(dealt, own, "dealt once each");
}

/// A keep undone once the filter hides its card leaves the pile on screen alone.
#[test]
fn undoing_a_keep_the_filter_hides_moves_nothing() {
    let mut state = loaded(boards_deck());
    let _ = state.update(Action::Keep);
    let mut filter = CardQueryBuilder::default();
    filter.set_name_contains("m3");
    let _ = state.update(Action::Filter(filter));
    assert_eq!(names(&state), ["m3"]);
    assert_eq!(
        state.update(Action::Undo),
        [Effect::Confirm(Toast::quick(ToastKind::Info, UNDID_KEEP))]
    );
    assert_eq!(top(&state).as_deref(), Some("m3"));
}

/// Leaving Remove and coming back keeps which card each keep was of, and on which board.
#[test]
fn a_keep_undone_after_coming_back_to_remove_is_on_top() {
    let deck = boards_deck();
    let mut state = loaded(deck.clone());
    let first = top(&state);
    let _ = state.update(Action::Keep);
    let second = top(&state);
    let _ = state.update(Action::Keep);
    let _ = state.update(Action::PickBoard(BoardFilter::Maybeboard));
    let _ = state.update(Action::Keep);
    let parked = state.parked().expect("three swipes park");

    let mut back = State::new();
    let ticket = ticket_of(&back.update(Action::Load {
        deck_id: deck.deck_profile.id,
        filter: CardQueryBuilder::default(),
    }));
    let _ = back.update(Action::Resume(Box::new(parked)));
    let _ = back.update(Action::Loaded {
        ticket,
        deck: Box::new(deck),
    });
    let _ = back.update(Action::PickBoard(BoardFilter::Deck));
    let _ = back.update(Action::Undo);
    assert_eq!(top(&back), first, "Maybe's keep moves nothing on Main");
    let _ = back.update(Action::Undo);
    assert_eq!(top(&back), second, "Main's last keep puts its card on top");
    let _ = back.update(Action::Undo);
    assert_eq!(top(&back), first, "then the one before it");
}

/// The orderings of one card's remove, its undo and a second remove while the first restore is
/// out, each reply landing (L) or failing (F): R remove, D its delete, U undo, RS the restore.
mod orderings {
    use super::*;

    /// Opt with `row` as its deck row, beside Shock on the same board, that board shown.
    fn with_opt(row: impl FnOnce(&mut DeckCard)) -> (State, DeckEntry) {
        let mut built = deck_of(&["Opt", "Shock"]);
        row(&mut built.entries[0].deck_card);
        built.entries[1].deck_card.board = built.entries[0].deck_card.board;
        let opt = built.entries[0].clone();
        let board = filter_of(opt.deck_card.board);
        let mut state = loaded(built);
        let _ = state.update(Action::PickBoard(board));
        assert_eq!(top(&state).as_deref(), Some("Opt"));
        (state, opt)
    }

    /// Removes Opt and lands its delete, then undoes it: the restore's ticket and the log entry.
    fn removed_and_undone(state: &mut State) -> (Ticket, UndoAction) {
        let recorded = swipe_and_land(state, Action::Remove);
        let restore = ticket_of(&undo_with(state, Some(recorded.clone())));
        (restore, recorded)
    }

    /// The server's row for a restore of `opt`: what it sent, never the flag.
    fn restored_row(opt: &DeckEntry) -> DeckCard {
        let mut row = opt.deck_card.clone();
        row.flagged = false;
        row
    }

    fn restore_of(effects: &[Effect]) -> Option<(Board, i32)> {
        effects.iter().find_map(|e| match e {
            Effect::RestoreDeckCard {
                board, quantity, ..
            } => Some((*board, *quantity)),
            Effect::OfferHint(_)
            | Effect::FetchDeck { .. }
            | Effect::DeleteDeckCard { .. }
            | Effect::MoveDeckCard { .. }
            | Effect::TakeUndo { .. }
            | Effect::RestoreStar { .. }
            | Effect::RestoreFlag { .. }
            | Effect::RestoreBoard { .. }
            | Effect::RecordUndo { .. }
            | Effect::PruneUndo { .. }
            | Effect::Enter(_)
            | Effect::Navigate(_)
            | Effect::Replace(_)
            | Effect::Toast(_)
            | Effect::Confirm(_)
            | Effect::Quiet(_) => None,
        })
    }

    fn holds(state: &State, opt: &DeckEntry) -> bool {
        state
            .entries()
            .iter()
            .any(|e| e.card.scryfall_data.id == opt.card.scryfall_data.id)
    }

    fn on_stack(state: &State) -> bool {
        names(state).iter().any(|n| n == "Opt")
    }

    #[test]
    fn a_sideboard_row_of_three_flagged_keeps_its_board_copies_and_flag() {
        let (mut state, opt) = with_opt(|row| {
            row.board = Board::Sideboard;
            row.quantity = Quantity::new(3).unwrap();
            row.flagged = true;
        });
        let (restore, _) = removed_and_undone(&mut state);
        let again = ticket_of(&state.update(Action::Remove));
        let _ = state.update(Action::Restored {
            ticket: restore,
            deck_card: Box::new(restored_row(&opt)),
        });
        let logged = match state.update(Action::Landed { ticket: again }).as_slice() {
            [Effect::RecordUndo { action, .. }] => action.clone(),
            other => panic!("{other:?}"),
        };
        let UndoAction::Removed { entry, baseline } = &logged else {
            panic!("{logged:?}");
        };
        assert_eq!(
            (entry.deck_card.board, *baseline, entry.deck_card.flagged),
            (Board::Sideboard, 3, true)
        );
        assert_eq!(
            restore_of(&undo_with(&mut state, Some(logged))),
            Some((Board::Sideboard, 3))
        );
    }

    #[test]
    fn rs_failed_then_d_failed_puts_the_old_entry_back_and_the_next_undo_restores() {
        let (mut state, opt) = with_opt(|_| {});
        let (restore, recorded) = removed_and_undone(&mut state);
        let again = ticket_of(&state.update(Action::Remove));
        assert_eq!(
            refetched(state.update(Action::Failed { ticket: restore })),
            [Effect::RecordUndo {
                deck_id: opt.deck_card.deck_id,
                action: recorded.clone()
            }],
            "the failed restore puts its log entry back"
        );
        assert_eq!(
            state.update(Action::Failed { ticket: again }),
            NOTHING,
            "one fetch again is already out"
        );
        assert!(
            !holds(&state, &opt) && !on_stack(&state),
            "the card stays out"
        );
        assert_eq!(
            restore_of(&undo_with(&mut state, Some(recorded))),
            Some((Board::Deck, 1))
        );
    }

    #[test]
    fn an_undo_held_on_a_delete_whose_restore_fails_logs_the_row_for_the_deck_page() {
        let (mut state, opt) = with_opt(|_| {});
        let delete = ticket_of(&state.update(Action::Remove));
        let _ = state.update(Action::Undo);
        let restore = ticket_of(&state.update(Action::Landed { ticket: delete }));
        let again = ticket_of(&state.update(Action::Remove));
        let effects = refetched(state.update(Action::Failed { ticket: restore }));
        let [Effect::RecordUndo { action, .. }] = effects.as_slice() else {
            panic!("the deck page gets an undo entry: {effects:?}");
        };
        assert_eq!(
            *action,
            UndoAction::Removed {
                entry: Box::new(opt.clone()),
                baseline: 1
            }
        );
        assert_eq!(
            state.update(Action::Failed { ticket: again }),
            NOTHING,
            "one fetch again is already out"
        );
        assert!(!holds(&state, &opt) && !on_stack(&state));
    }

    #[test]
    fn an_undo_of_the_second_remove_ends_with_the_card_off_the_stack_when_the_restore_fails() {
        let (mut state, opt) = with_opt(|_| {});
        let (restore, _) = removed_and_undone(&mut state);
        let again = ticket_of(&state.update(Action::Remove));
        let _ = state.update(Action::Undo);
        assert!(on_stack(&state), "the held undo brings it back at once");
        let _ = state.update(Action::Failed { ticket: restore });
        assert!(
            !on_stack(&state),
            "the card is not in the deck, so it leaves the stack"
        );
        let effects = state.update(Action::Failed { ticket: again });
        assert!(toasts(&effects).is_empty(), "no Undid remove: {effects:?}");
        assert!(!holds(&state, &opt) && !on_stack(&state));
    }

    #[test]
    fn a_failed_second_delete_writes_no_flag_and_takes_the_server_s_row() {
        let (mut state, opt) = with_opt(|row| row.flagged = true);
        let mut server = server_deck(&state);
        server.entries[0].deck_card = restored_row(&opt);
        let (restore, _) = removed_and_undone(&mut state);
        let again = ticket_of(&state.update(Action::Remove));
        let _ = state.update(Action::Undo);
        let _ = state.update(Action::Restored {
            ticket: restore,
            deck_card: Box::new(restored_row(&opt)),
        });
        let effects = state.update(Action::Failed { ticket: again });
        assert!(
            !effects
                .iter()
                .any(|e| matches!(e, Effect::RestoreFlag { .. })),
            "a second failure can't unflag what the server holds: {effects:?}"
        );
        assert_eq!(
            toasts(&effects),
            [Toast::quick(ToastKind::Success, UNDID_REMOVE)]
        );
        let _ = resync(&mut state, &effects, server);
        assert!(holds(&state, &opt) && on_stack(&state));
        assert!(
            !state.entries().iter().any(|e| e.deck_card.flagged),
            "the row as the server holds it"
        );
    }

    #[test]
    fn a_second_remove_undone_after_its_restore_lands_restores_again_with_the_right_row() {
        let (mut state, opt) = with_opt(|row| row.quantity = Quantity::new(2).unwrap());
        let (restore, _) = removed_and_undone(&mut state);
        let again = ticket_of(&state.update(Action::Remove));
        let _ = state.update(Action::Restored {
            ticket: restore,
            deck_card: Box::new(restored_row(&opt)),
        });
        let _ = state.update(Action::Undo);
        let effects = state.update(Action::Landed { ticket: again });
        assert_eq!(restore_of(&effects), Some((Board::Deck, 2)), "{effects:?}");
    }

    #[test]
    fn two_cards_undone_find_their_own_restores_with_one_removed_again() {
        let built = deck_of(&["Opt", "Shock", "Bolt"]);
        let (opt, shock) = (built.entries[0].clone(), built.entries[1].clone());
        let mut state = loaded(built);
        let opt_log = swipe_and_land(&mut state, Action::Remove);
        let shock_log = swipe_and_land(&mut state, Action::Remove);
        let shock_restore = ticket_of(&undo_with(&mut state, Some(shock_log)));
        let opt_restore = ticket_of(&undo_with(&mut state, Some(opt_log)));
        assert_eq!(top(&state).as_deref(), Some("Opt"));
        let _ = state.update(Action::Restored {
            ticket: opt_restore,
            deck_card: Box::new(opt.deck_card.clone()),
        });
        // Opt goes again while Shock's restore is still out.
        let again = ticket_of(&state.update(Action::Remove));
        let _ = state.update(Action::Restored {
            ticket: shock_restore,
            deck_card: Box::new(shock.deck_card.clone()),
        });
        assert!(holds(&state, &shock) && !holds(&state, &opt));
        assert_eq!(
            state.update(Action::Landed { ticket: again }),
            [Effect::RecordUndo {
                deck_id: opt.deck_card.deck_id,
                action: UndoAction::Removed {
                    entry: Box::new(opt),
                    baseline: 1
                }
            }]
        );
    }
}

#[test]
fn a_resync_that_failed_goes_out_again_at_the_next_swipe() {
    let mut state = loaded(deck_of(&["Opt", "Shock", "Ponder"]));
    let delete = ticket_of(&state.update(Action::Remove));
    let fetch = ticket_of(&state.update(Action::Failed { ticket: delete }));
    // The fetch fails too, with the connection still up: no online event will come.
    assert_eq!(state.update(Action::Failed { ticket: fetch }), NOTHING);
    let effects = state.update(Action::Keep);
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::FetchDeck { .. })),
        "the swipe sends the owed resync: {effects:?}"
    );
    assert!(
        !state
            .update(Action::Keep)
            .iter()
            .any(|e| matches!(e, Effect::FetchDeck { .. })),
        "once"
    );
}

#[test]
fn a_deck_read_again_keeps_the_pile_and_updates_the_count() {
    let mut state = loaded(deck_of(&["Opt", "Shock", "Ponder", "Duress"]));
    let undo = swipe_and_land(&mut state, Action::Remove);
    let _ = state.update(Action::Keep);
    let (pile, on_top) = (names(&state), top(&state));
    let count = |state: &State| {
        let entries = state.entries().iter();
        entries.map(|e| *e.deck_card.quantity).sum::<i32>()
    };
    let before = count(&state);

    let mut server = server_deck(&state);
    server.entries[0].deck_card.quantity = Quantity::new(2).unwrap();
    let in_deck: Vec<Uuid> = (server.entries.iter())
        .map(|e| e.card.scryfall_data.id)
        .collect();
    let ticket = ticket_of(&state.update(Action::Settled));
    assert_eq!(state.status(), Status::Loaded, "the pile stays up");
    let effects = state.update(Action::Loaded {
        ticket,
        deck: Box::new(server),
    });
    let UndoAction::Removed { entry, .. } = &undo else {
        panic!("a remove is logged as one: {undo:?}")
    };
    let [Effect::PruneUndo { in_deck: kept, .. }] = effects.as_slice() else {
        panic!("one read, which only prunes: {effects:?}")
    };
    assert_eq!(*kept, in_deck);
    assert!(
        !kept.contains(&entry.card.scryfall_data.id),
        "the undo log keeps it"
    );
    assert_eq!(count(&state), before + 1);
    assert_eq!((names(&state), top(&state)), (pile, on_top));
    // The keep, then the remove, are still there to undo.
    let _ = state.update(Action::Undo);
    assert_eq!(names(&state).len(), 3);
    let _ = undo_with(&mut state, Some(undo));
    assert_eq!(names(&state).len(), 4);
}

#[test]
fn a_save_that_settles_before_the_deck_is_in_reads_nothing_more() {
    let (mut state, _) = loading(&deck_profile("Trim"));
    assert_eq!(state.update(Action::Settled), NOTHING);
}

/// Random orderings of removes, undos, and their requests landing or failing, for two cards,
/// against a fake server: once every request is answered, the model holds what the server does.
mod random_orderings {
    use super::*;

    /// A request out to the fake server. A fetch holds the deck once the server has read it,
    /// which may be well before its reply arrives.
    #[derive(Debug, Clone)]
    enum Request {
        Fetch(Option<Box<Deck>>),
        Delete(Uuid),
        Restore(Box<DeckEntry>),
        Flag(Uuid),
    }

    impl Request {
        /// A short name for a failing seed's steps.
        fn label(&self, names: &[DeckEntry]) -> String {
            let name = |id: Uuid| {
                names
                    .iter()
                    .find(|e| e.card.scryfall_data.id == id)
                    .map_or_else(String::new, |e| e.card.scryfall_data.name.clone())
            };
            match self {
                Self::Fetch(_) => "Fetch".to_owned(),
                Self::Delete(id) => format!("Delete {}", name(*id)),
                Self::Flag(id) => format!("Flag {}", name(*id)),
                Self::Restore(entry) => format!("Restore {}", entry.card.scryfall_data.name),
            }
        }

        /// The card whose writes reach the server in order, as the clients key them.
        fn card(&self) -> Option<Uuid> {
            match self {
                Self::Fetch(_) => None,
                Self::Delete(id) | Self::Flag(id) => Some(*id),
                Self::Restore(entry) => Some(entry.card.scryfall_data.id),
            }
        }
    }

    /// How the server answers a request. `Late` tells the client the write failed and applies
    /// it when the server next answers anything, as a write that timed out on the client and
    /// reached the server afterwards.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Reply {
        Lands,
        Fail,
        Lost,
        Late,
    }

    struct World {
        state: State,
        server: Deck,
        log: Vec<UndoAction>,
        out: Vec<(Ticket, Request)>,
        /// Writes told failed that the server has yet to apply.
        late: Vec<Request>,
        seed: u64,
    }

    impl World {
        fn roll(&mut self, below: usize) -> usize {
            self.seed ^= self.seed << 13;
            self.seed ^= self.seed >> 7;
            self.seed ^= self.seed << 17;
            usize::try_from(
                self.seed
                    .checked_rem(u64::try_from(below).unwrap())
                    .unwrap(),
            )
            .unwrap()
        }

        fn send(&mut self, action: Action) {
            for effect in self.state.update(action) {
                self.perform(effect);
            }
        }

        fn perform(&mut self, effect: Effect) {
            match effect {
                Effect::FetchDeck { ticket, .. } => self.out.push((ticket, Request::Fetch(None))),
                Effect::DeleteDeckCard {
                    ticket, card_id, ..
                } => self.out.push((ticket, Request::Delete(card_id))),
                Effect::RestoreFlag {
                    ticket, card_id, ..
                } => self.out.push((ticket, Request::Flag(card_id))),
                Effect::RestoreDeckCard {
                    ticket,
                    deck_id,
                    card,
                    board,
                    quantity,
                    mvp_at,
                    finish,
                } => {
                    let mut entry = crate::add::entry(deck_id, *card, board);
                    entry.deck_card.quantity = Quantity::new(quantity).unwrap();
                    entry.deck_card.mvp_at = mvp_at;
                    entry.deck_card.finish = finish;
                    self.out.push((ticket, Request::Restore(Box::new(entry))));
                }
                Effect::TakeUndo { ticket, claim, .. } => {
                    let taken = self
                        .log
                        .iter()
                        .rposition(|a| claim.matches(a))
                        .map(|at| self.log.remove(at));
                    self.send(Action::Taken { ticket, taken });
                }
                Effect::RecordUndo { action, .. } => self.log.push(action),
                Effect::PruneUndo { in_deck, .. } => {
                    crate::stores::undo::drop_removals_of(&mut self.log, &in_deck);
                }
                Effect::OfferHint(_)
                | Effect::MoveDeckCard { .. }
                | Effect::RestoreStar { .. }
                | Effect::RestoreBoard { .. }
                | Effect::Enter(_)
                | Effect::Navigate(_)
                | Effect::Replace(_)
                | Effect::Toast(_)
                | Effect::Confirm(_)
                | Effect::Quiet(_) => {}
            }
        }

        /// Answers the request at `at` as the server would: a create of a row that exists and a
        /// write to a row that is gone fail. `Fail` leaves the server alone; `Lost` applies the
        /// write and still tells the client it failed.
        fn answer(&mut self, at: usize, reply: Reply) {
            self.apply_late();
            let (ticket, request) = self.out.remove(at);
            if reply == Reply::Fail || (reply == Reply::Late && request.card().is_none()) {
                return self.send(Action::Failed { ticket });
            }
            if reply == Reply::Late {
                self.late.push(request);
                return self.send(Action::Failed { ticket });
            }
            let rows = &mut self.server.entries;
            let at_row = |rows: &[DeckEntry], id: Uuid| {
                rows.iter().position(|e| e.card.scryfall_data.id == id)
            };
            let action = match request {
                Request::Fetch(read) => Action::Loaded {
                    ticket,
                    deck: read.unwrap_or_else(|| Box::new(self.server.clone())),
                },
                Request::Delete(id) => match at_row(rows, id) {
                    Some(row) => {
                        rows.remove(row);
                        Action::Landed { ticket }
                    }
                    None => Action::Failed { ticket },
                },
                Request::Flag(id) => match at_row(rows, id) {
                    Some(row) => {
                        rows[row].deck_card.flagged = true;
                        Action::Landed { ticket }
                    }
                    None => Action::Failed { ticket },
                },
                Request::Restore(entry) => {
                    if at_row(rows, entry.card.scryfall_data.id).is_some() {
                        Action::Failed { ticket }
                    } else {
                        rows.push((*entry).clone());
                        Action::Restored {
                            ticket,
                            deck_card: Box::new(entry.deck_card),
                        }
                    }
                }
            };
            self.send(if reply == Reply::Lost {
                Action::Failed { ticket }
            } else {
                action
            });
        }

        /// Applies the writes the client was told failed, as the server would have: a create of a
        /// row that exists and a write to a row that is gone do nothing.
        fn apply_late(&mut self) {
            let rows = &mut self.server.entries;
            for request in self.late.drain(..) {
                let at_row = rows
                    .iter()
                    .position(|e| request.card() == Some(e.card.scryfall_data.id));
                match (request, at_row) {
                    (Request::Delete(_), Some(row)) => {
                        rows.remove(row);
                    }
                    (Request::Flag(_), Some(row)) => rows[row].deck_card.flagged = true,
                    (Request::Restore(entry), None) => rows.push(*entry),
                    _ => {}
                }
            }
        }

        /// The server reads the unread fetch at `at` now; its reply comes later.
        fn read(&mut self, at: usize) {
            if let Request::Fetch(read @ None) = &mut self.out[at].1 {
                *read = Some(Box::new(self.server.clone()));
            }
        }

        /// The requests that may be answered now: each card's oldest write, and any fetch.
        fn ready(&self) -> Vec<usize> {
            (0..self.out.len())
                .filter(|&i| {
                    let card = self.out[i].1.card();
                    card.is_none() || self.out[..i].iter().all(|(_, r)| r.card() != card)
                })
                .collect()
        }
    }

    /// A row as the screen and the server both see it.
    fn rows(entries: &[DeckEntry]) -> Vec<(String, Board, i32, bool)> {
        let mut rows: Vec<_> = entries
            .iter()
            .map(|e| {
                let d = &e.deck_card;
                (
                    e.card.scryfall_data.name.clone(),
                    d.board,
                    *d.quantity,
                    d.flagged,
                )
            })
            .collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        rows
    }

    #[test]
    fn once_every_request_is_answered_the_screen_holds_what_the_server_does() {
        for seed in 1..=5000_u64 {
            let mut built = deck_of(&["Opt", "Shock", "Ponder"]);
            for entry in &mut built.entries {
                entry.deck_card.board = Board::Sideboard;
            }
            built.entries[0].deck_card.quantity = Quantity::new(3).unwrap();
            built.entries[0].deck_card.flagged = true;
            let mut world = World {
                state: loaded(built.clone()),
                server: built,
                log: Vec::new(),
                out: Vec::new(),
                late: Vec::new(),
                seed: seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1,
            };
            let names_of = world.server.entries.clone();
            world.send(Action::PickBoard(BoardFilter::Sideboard));
            let mut steps = Vec::new();
            for _ in 0..40 {
                let ready = world.ready();
                match world.roll(8) {
                    0 => {
                        steps.push("R".to_owned());
                        world.send(Action::Remove);
                    }
                    1 => {
                        steps.push("U".to_owned());
                        world.send(Action::Undo);
                    }
                    2 => {
                        steps.push("K".to_owned());
                        world.send(Action::Keep);
                    }
                    7 if !world.out.is_empty() => {
                        let at = world.roll(world.out.len());
                        steps.push(format!("read {}", world.out[at].1.label(&names_of)));
                        world.read(at);
                    }
                    pick if !ready.is_empty() && pick < 7 => {
                        let at = ready[world.roll(ready.len())];
                        let reply = match pick {
                            4 => Reply::Fail,
                            5 => Reply::Lost,
                            6 => Reply::Late,
                            _ => Reply::Lands,
                        };
                        steps.push(format!("{reply:?} {}", world.out[at].1.label(&names_of)));
                        world.answer(at, reply);
                    }
                    _ => {}
                }
            }
            world.apply_late();
            world.send(Action::Online);
            while let Some(&at) = world.ready().first() {
                world.answer(at, Reply::Lands);
            }
            assert_eq!(
                rows(world.state.entries()),
                rows(&world.server.entries),
                "seed {seed}: {steps:?}"
            );
            let mut stacked: Vec<String> = names(&world.state);
            stacked.sort();
            let held: Vec<String> = rows(&world.server.entries)
                .into_iter()
                .map(|r| r.0)
                .collect();
            assert_eq!(
                stacked, held,
                "seed {seed}: the stack holds the deck: {steps:?}"
            );
            let mut removed: Vec<String> = world
                .log
                .iter()
                .filter_map(|a| {
                    if let UndoAction::Removed { entry, .. } = a {
                        Some(entry.card.scryfall_data.name.clone())
                    } else {
                        None
                    }
                })
                .collect();
            assert!(
                removed.iter().all(|name| !held.contains(name)),
                "seed {seed}: the log removes no card the deck holds: {removed:?} {steps:?}"
            );
            let logged = removed.len();
            removed.sort();
            removed.dedup();
            assert_eq!(
                removed.len(),
                logged,
                "seed {seed}: one removal per card: {steps:?}"
            );
        }
    }

    /// Answers the first request ready now whose label starts with `kind`.
    fn answer_kind(world: &mut World, names: &[DeckEntry], kind: &str, reply: Reply) {
        let at = world
            .ready()
            .into_iter()
            .find(|&i| world.out[i].1.label(names).starts_with(kind))
            .unwrap_or_else(|| panic!("no {kind} ready"));
        world.answer(at, reply);
    }

    #[test]
    fn a_restore_that_lands_after_its_failure_leaves_no_removal_of_the_card_on_the_log() {
        let built = deck_of(&["Opt"]);
        let names_of = built.entries.clone();
        let mut world = World {
            state: loaded(built.clone()),
            server: built,
            log: Vec::new(),
            out: Vec::new(),
            late: Vec::new(),
            seed: 1,
        };
        world.send(Action::Remove);
        answer_kind(&mut world, &names_of, "Delete", Reply::Lands);
        world.send(Action::Undo);
        // Removed again while its restore is out: the delete waits behind the restore.
        world.send(Action::Remove);
        answer_kind(&mut world, &names_of, "Restore", Reply::Lost);
        answer_kind(&mut world, &names_of, "Fetch", Reply::Lands);
        // Undone while that delete is out: the card's restore follows the delete.
        world.send(Action::Undo);
        answer_kind(&mut world, &names_of, "Delete", Reply::Lands);
        // The restore lands before any fetch reads the deck again.
        answer_kind(&mut world, &names_of, "Restore", Reply::Lands);
        assert!(
            !world
                .log
                .iter()
                .any(|a| matches!(a, UndoAction::Removed { .. })),
            "no removal of a card the deck holds: {:?}",
            world.log
        );
        while let Some(&at) = world.ready().first() {
            world.answer(at, Reply::Lands);
        }
        assert_eq!(rows(world.state.entries()), rows(&world.server.entries));
        assert_eq!(names(&world.state), ["Opt"], "the card is back");
    }
}

#[test]
fn a_refused_move_puts_the_card_back_and_leaves_nothing_to_undo() {
    let mut state = loaded(deck_of(&["A", "B", "C"]));
    let effects = state.update(Action::Move);
    assert!(state.can_undo());
    let failed = state.update(Action::Failed {
        ticket: ticket_of(&effects),
    });
    assert!(
        failed.contains(&Effect::Quiet(Toast::quick(ToastKind::Error, NOT_MOVED))),
        "the chip says so: {failed:?}"
    );
    assert!(!state.can_undo(), "nothing to undo");
    assert!(
        state
            .entries()
            .iter()
            .all(|e| e.deck_card.board == Board::Deck),
        "every row on the main board"
    );
    assert!(
        names(&state).contains(&"A".to_owned()),
        "A is back in the stack"
    );
}

#[test]
fn a_refused_remove_puts_the_card_back_on_top_and_the_chip_says_so() {
    let mut state = loaded(deck_of(&["A", "B", "C"]));
    let effects = state.update(Action::Remove);
    assert_eq!(top(&state).as_deref(), Some("B"), "the swipe advanced");
    let failed = state.update(Action::Failed {
        ticket: ticket_of(&effects),
    });
    assert!(
        failed.contains(&Effect::Quiet(Toast::quick(ToastKind::Error, NOT_REMOVED))),
        "the chip says so: {failed:?}"
    );
    assert_eq!(top(&state).as_deref(), Some("A"), "A is back on top");
    assert!(!state.can_undo(), "nothing to undo");
    assert!(
        state
            .entry(
                state
                    .current()
                    .map_or_else(Uuid::nil, |c| c.scryfall_data.id)
            )
            .is_some()
    );
}

#[test]
fn the_last_card_removed_or_moved_still_says_what_the_swipe_did() {
    for (action, said) in [
        (Action::Remove, Toast::quick(ToastKind::Success, REMOVED)),
        (
            Action::Move,
            Toast::quick(ToastKind::Info, MOVED_TO_MAYBEBOARD),
        ),
    ] {
        let mut state = loaded(deck_of(&["Opt"]));
        let effects = state.update(action);
        assert_eq!(state.status(), Status::Empty);
        assert_eq!(state.empty_note(), Some(NOTHING_ON_BOARD));
        assert!(
            effects.contains(&Effect::Confirm(said)),
            "the swipe's own words reach the Last chip beside the empty card: {effects:?}"
        );
        assert!(
            !effects.iter().any(|e| matches!(e, Effect::Toast(_))),
            "and no toast repeats the empty card's line: {effects:?}"
        );
    }
}

#[test]
fn a_deck_with_its_last_card_taken_off_shows_a_zero_price_with_no_sign() {
    let mut built = deck_of(&["Opt"]);
    built.entries[0].card.scryfall_data.prices.usd = Some("1.34".to_owned());
    let mut state = loaded(built);
    let _ = state.update(Action::Remove);
    let drawer = state.drawer().expect("the deck is in");
    assert_eq!(drawer.targets.last().map(String::as_str), Some("$0.00"));
}

#[test]
fn a_land_target_that_is_off_means_no_land_toast() {
    for off in [false, true] {
        let mut built = deck_of(&["Forest"]);
        built.entries[0].card.scryfall_data.type_line = Some("Basic Land".to_owned());
        built.deck_profile.land_target = Some(1);
        if off {
            built.deck_profile.targets_off = [zwipe_core::domain::deck::TargetKind::Lands]
                .into_iter()
                .collect();
        }
        let mut state = loaded(built);
        let warned = toasts(&state.update(Action::Remove))
            .iter()
            .any(|toast| toast.kind == ToastKind::Warning);
        assert_eq!(warned, !off);
    }
}

/// Undoes the newest swipe, answering a claim with no log entry when one is asked for, and
/// returns the ticket of the write that reverses it.
fn undo_unlogged(state: &mut State) -> Ticket {
    let effects = state.update(Action::Undo);
    let ticket = ticket_of(&effects);
    if matches!(effects.as_slice(), [Effect::TakeUndo { .. }]) {
        return ticket_of(&state.update(Action::Taken {
            ticket,
            taken: None,
        }));
    }
    ticket
}

/// The undo log entries `effects` record.
fn recorded(effects: &[Effect]) -> Vec<&UndoAction> {
    effects
        .iter()
        .filter_map(|e| {
            if let Effect::RecordUndo { action, .. } = e {
                Some(action)
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn a_move_undone_before_it_lands_leaves_no_entry() {
    let mut state = loaded(deck_of(&["Opt", "Shock"]));
    let moved = ticket_of(&state.update(Action::Move));
    let undone = undo_unlogged(&mut state);
    assert_eq!(state.update(Action::Landed { ticket: moved }), NOTHING);
    let _ = state.update(Action::Landed { ticket: undone });
    assert_eq!(state.entries()[0].deck_card.board, Board::Deck);
    assert!(!state.can_undo(), "nothing left to undo");
}

/// The card's first move left the main board too, so its entry fits a claim for the third.
#[test]
fn undoing_a_move_still_out_leaves_an_older_moves_entry_on_the_log() {
    let mut state = loaded(deck_of(&["Opt"]));
    let _ = swipe_and_land(&mut state, Action::Move);
    let _ = state.update(Action::PickBoard(BoardFilter::Maybeboard));
    let _ = swipe_and_land(&mut state, Action::Move);
    let _ = state.update(Action::PickBoard(BoardFilter::Deck));
    let _ = state.update(Action::Move);
    let effects = state.update(Action::Undo);
    assert!(
        matches!(
            effects.as_slice(),
            [
                Effect::Enter(_),
                Effect::RestoreBoard {
                    board: Board::Deck,
                    ..
                }
            ]
        ),
        "the move back goes out with no claim: {effects:?}"
    );
}

#[test]
fn a_refused_undo_of_a_move_can_be_tried_again() {
    let mut state = loaded(deck_of(&["Opt", "Shock"]));
    let logged = swipe_and_land(&mut state, Action::Move);
    let ticket = ticket_of(&undo_with(&mut state, Some(logged.clone())));
    let failed = state.update(Action::Failed { ticket });
    assert_eq!(recorded(&failed), [&logged], "its entry is back on the log");
    assert_eq!(names(&state), ["Shock"], "the card is off the pile again");

    let again = state.update(Action::Undo);
    assert!(
        matches!(
            again.as_slice(),
            [Effect::TakeUndo {
                claim: UndoClaim::MovedBoard { .. },
                ..
            }]
        ),
        "the same move is undone: {again:?}"
    );
    let effects = state.update(Action::Taken {
        ticket: ticket_of(&again),
        taken: Some(logged),
    });
    let _ = state.update(Action::Landed {
        ticket: ticket_of(&effects),
    });
    assert_eq!(state.entries()[0].deck_card.board, Board::Deck);
    assert_eq!(top(&state).as_deref(), Some("Opt"));
    assert!(!state.can_undo());
}

/// An undo pressed before its move lands, then refused: the move stands, so it is logged once,
/// whichever answer comes first, and Undo takes it back.
#[test]
fn a_refused_undo_of_a_move_still_out_logs_the_move_once() {
    for move_first in [true, false] {
        let mut state = loaded(deck_of(&["Opt", "Shock"]));
        let moved = ticket_of(&state.update(Action::Move));
        let undone = undo_unlogged(&mut state);
        let (landed, failed) = (
            Action::Landed { ticket: moved },
            Action::Failed { ticket: undone },
        );
        let answers = if move_first {
            [landed, failed]
        } else {
            [failed, landed]
        };
        let effects: Vec<Effect> = answers.into_iter().flat_map(|a| state.update(a)).collect();
        assert!(
            matches!(
                recorded(&effects).as_slice(),
                [UndoAction::MovedBoard {
                    from: Board::Deck,
                    ..
                }]
            ),
            "move first {move_first}: {effects:?}"
        );
        assert_eq!(state.entries()[0].deck_card.board, Board::Maybeboard);
        assert!(state.can_undo(), "move first {move_first}");
    }
}

#[test]
fn a_move_and_its_undo_both_refused_leave_nothing_to_undo() {
    let mut state = loaded(deck_of(&["Opt", "Shock"]));
    let moved = ticket_of(&state.update(Action::Move));
    let undone = undo_unlogged(&mut state);
    let mut effects = state.update(Action::Failed { ticket: moved });
    effects.extend(state.update(Action::Failed { ticket: undone }));
    assert_eq!(recorded(&effects), Vec::<&UndoAction>::new());
    assert!(!state.can_undo(), "the card never left");
    assert_eq!(state.entries()[0].deck_card.board, Board::Deck);
}
