use zwipe_core::domain::deck::{ImportedCard, UnresolvedCard};

use super::*;

/// No effects, for comparing against.
const NONE: [Effect; 0] = [];

fn opened() -> (State, Uuid) {
    let deck_id = Uuid::new_v4();
    let mut state = State::new();
    let _ = state.update(Action::Open(deck_id));
    (state, deck_id)
}

fn submit(state: &mut State, input: &str) -> Vec<Effect> {
    state.update(Action::Submit {
        input: input.to_owned(),
    })
}

/// Submits `input` and returns the import's ticket.
fn send(state: &mut State, input: &str) -> Ticket {
    match submit(state, input).as_slice() {
        [Effect::ImportDeckCards { ticket, .. } | Effect::ImportArchidektDeck { ticket, .. }] => {
            *ticket
        }
        other => panic!("expected one import, got {other:?}"),
    }
}

fn result(imported: &[&str], unresolved: &[&str]) -> ImportDeckCardsResult {
    ImportDeckCardsResult {
        imported: imported
            .iter()
            .map(|name| ImportedCard {
                name: (*name).to_owned(),
                quantity: 1,
            })
            .collect(),
        unresolved: unresolved
            .iter()
            .map(|name| UnresolvedCard {
                name: (*name).to_owned(),
                reason: "not found".to_owned(),
            })
            .collect(),
        ..ImportDeckCardsResult::default()
    }
}

fn names(state: &State) -> Option<(Vec<String>, Vec<String>)> {
    state.result().map(|r| {
        (
            r.imported.iter().map(|c| c.name.clone()).collect(),
            r.unresolved.iter().map(|c| c.name.clone()).collect(),
        )
    })
}

#[test]
fn the_screen_opens_on_text_add_and_main_with_nothing_sent() {
    let state = State::new();
    assert_eq!(state.deck_id(), None);
    assert_eq!(state.source(), Source::Text);
    assert_eq!(state.mode(), ImportMode::Add);
    assert_eq!(state.board(), Board::Main);
    assert!(!state.importing());
    assert!(state.result().is_none());
    assert_eq!(state.submit_label(), IMPORT);
}

#[test]
fn opening_offers_the_hint_once_per_visit() {
    let deck_id = Uuid::new_v4();
    let mut state = State::new();
    assert_eq!(
        state.update(Action::Open(deck_id)),
        [Effect::OfferHint(OneTimeHint::Import)]
    );
    assert_eq!(state.deck_id(), Some(deck_id));
    assert_eq!(state.update(Action::Open(deck_id)), NONE);
}

#[test]
fn reopening_always_starts_on_add() {
    let (mut state, deck_id) = opened();
    let _ = state.update(Action::PickMode(ImportMode::Replace));
    let _ = state.update(Action::Open(deck_id));
    assert_eq!(
        state.mode(),
        ImportMode::Add,
        "a closed drawer never reopens on Replace"
    );
}

#[test]
fn the_picks_change_what_shows() {
    let (mut state, _) = opened();
    assert_eq!(state.update(Action::PickSource(Source::Archidekt)), NONE);
    assert_eq!(state.update(Action::PickMode(ImportMode::Replace)), NONE);
    assert_eq!(state.update(Action::PickBoard(Board::Side)), NONE);
    assert_eq!(state.source(), Source::Archidekt);
    assert_eq!(state.mode(), ImportMode::Replace);
    assert_eq!(state.board(), Board::Side);
    assert_eq!(state.submit_label(), REPLACE);
}

#[test]
fn the_explainer_follows_the_mode_and_board() {
    let (mut state, _) = opened();
    assert_eq!(
        state.explainer(),
        Explainer {
            before: "Adds to the ",
            board: "mainboard",
            after: ". Cards already there take the new quantity.",
            fills: None,
        }
    );
    let _ = state.update(Action::PickMode(ImportMode::Replace));
    let _ = state.update(Action::PickBoard(Board::Maybe));
    assert_eq!(
        state.explainer(),
        Explainer {
            before: "Replaces every card on the ",
            board: "maybeboard",
            after: ".",
            fills: None,
        }
    );
}

#[test]
fn an_archidekt_link_says_what_else_it_sets() {
    let (mut state, _) = opened();
    let _ = state.update(Action::PickSource(Source::Archidekt));
    assert_eq!(
        state.explainer().fills,
        Some("Also sets the format and commander if the deck has none.")
    );
}

#[test]
fn the_set_rows_list_the_format_then_the_command_zone() {
    let mut set = result(&["Sol Ring"], &[]);
    assert!(set_rows(&set).is_empty(), "a text import sets nothing");
    set.format_set = Some(zwipe_core::domain::deck::Format::Commander);
    set.commanders_set = vec![
        "Tymna the Weaver".to_owned(),
        "Thrasios, Triton Hero".to_owned(),
    ];
    assert_eq!(
        set_rows(&set),
        [
            ("Commander".to_owned(), "format"),
            ("Tymna the Weaver".to_owned(), "command zone"),
            ("Thrasios, Triton Hero".to_owned(), "command zone"),
        ]
    );
}

#[test]
fn main_sends_no_board() {
    let wires: Vec<Option<&str>> = Board::ALL.into_iter().map(Board::wire).collect();
    assert_eq!(wires, [None, Some("maybeboard"), Some("sideboard")]);
}

#[test]
fn a_text_import_sends_the_decklist_as_typed() {
    let (mut state, deck_id) = opened();
    let _ = state.update(Action::PickBoard(Board::Side));
    let effects = submit(&mut state, " 1 Sol Ring\n");
    let [
        Effect::ImportDeckCards {
            deck_id: sent,
            text,
            board,
            mode,
            ..
        },
    ] = effects.as_slice()
    else {
        panic!("expected a text import, got {effects:?}");
    };
    assert_eq!(
        (*sent, text.as_str(), *board, *mode),
        (deck_id, " 1 Sol Ring\n", Some("sideboard"), ImportMode::Add)
    );
    assert!(state.importing());
    assert_eq!(state.submit_label(), IMPORTING);
}

#[test]
fn an_archidekt_import_sends_the_link() {
    let (mut state, deck_id) = opened();
    let _ = state.update(Action::PickSource(Source::Archidekt));
    let _ = state.update(Action::PickMode(ImportMode::Replace));
    assert_eq!(
        submit(&mut state, "https://archidekt.com/decks/1"),
        [Effect::ConfirmReplace(Board::Main)]
    );
    let effects = state.update(Action::ConfirmReplace);
    let [
        Effect::ImportArchidektDeck {
            deck_id: sent,
            url,
            board,
            mode,
            ..
        },
    ] = effects.as_slice()
    else {
        panic!("expected an Archidekt import, got {effects:?}");
    };
    assert_eq!(
        (*sent, url.as_str(), *board, *mode),
        (
            deck_id,
            "https://archidekt.com/decks/1",
            None,
            ImportMode::Replace
        )
    );
}

#[test]
fn a_replace_asks_first_and_sends_only_once_confirmed() {
    let (mut state, _) = opened();
    let _ = state.update(Action::PickMode(ImportMode::Replace));
    let _ = state.update(Action::PickBoard(Board::Side));
    assert_eq!(
        submit(&mut state, "1 Sol Ring"),
        [Effect::ConfirmReplace(Board::Side)]
    );
    assert!(!state.importing(), "nothing goes out before the confirm");
    assert!(matches!(
        state.update(Action::ConfirmReplace).as_slice(),
        [Effect::ImportDeckCards { text, board: Some("sideboard"), .. }] if text == "1 Sol Ring"
    ));
    assert_eq!(state.update(Action::ConfirmReplace), NONE, "it sends once");
    assert_eq!(submit(&mut state, "   "), NONE, "a blank list never asks");
}

#[test]
fn the_replace_confirm_names_the_board() {
    assert_eq!(replace_title(Board::Main), "Replace the mainboard?");
    assert_eq!(
        replace_body(Board::Side),
        "Every card on the sideboard comes off. You can't undo this."
    );
}

#[test]
fn the_replace_confirm_names_every_board_the_list_clears() {
    let asked = |board: Board, text: &str| {
        let (mut state, _) = opened();
        let _ = state.update(Action::PickMode(ImportMode::Replace));
        let _ = state.update(Action::PickBoard(board));
        assert_eq!(submit(&mut state, text), [Effect::ConfirmReplace(board)]);
        replace_title(state.cleared())
    };
    let both = "1 Opt\nSB: 3 Duress";
    for (board, text, title) in [
        (Board::Main, "1 Opt", "Replace the mainboard?"),
        (Board::Main, "SB: 3 Duress", "Replace the sideboard?"),
        (Board::Main, "Sideboard\n3 Duress", "Replace the sideboard?"),
        (Board::Main, both, "Replace the mainboard and sideboard?"),
        (
            Board::Main,
            "1 Opt\nMaybeboard\n1 Shock\nSideboard\n3 Duress",
            "Replace the mainboard, maybeboard and sideboard?",
        ),
        (Board::Main, "Deck", "Replace the mainboard?"),
        (Board::Maybe, both, "Replace the maybeboard?"),
    ] {
        assert_eq!(asked(board, text), title, "{text:?}");
    }
}

#[test]
fn a_failed_sb_line_comes_back_with_its_mark() {
    let sent = "1 Opt\nSB: 2 Dures\nSB: 1 Negate";
    let (_, effects) = again_after(Source::Text, ImportMode::Add, sent, &["Dures"]);
    assert_eq!(effects, [Effect::Refill("SB: 2 Dures".to_owned())]);
}

#[test]
fn a_blank_input_sends_nothing() {
    let (mut state, _) = opened();
    assert!(!state.can_submit("  \n "));
    assert_eq!(submit(&mut state, "  \n "), NONE);
    assert!(!state.importing());
}

#[test]
fn nothing_sends_before_the_drawer_opens() {
    let mut state = State::new();
    assert_eq!(submit(&mut state, "1 Sol Ring"), NONE);
}

#[test]
fn a_second_submit_waits_for_the_first() {
    let (mut state, _) = opened();
    let _ = send(&mut state, "1 Sol Ring");
    assert!(!state.can_submit("1 Sol Ring"));
    assert_eq!(submit(&mut state, "1 Sol Ring"), NONE);
}

#[test]
fn an_import_with_cards_clears_undo_and_shows_the_results_with_no_toast() {
    let (mut state, deck_id) = opened();
    let ticket = send(&mut state, "2 Sol Ring");
    let effects = state.update(Action::Imported {
        ticket,
        result: result(&["Sol Ring", "Opt"], &[]),
    });
    assert_eq!(effects, [Effect::ClearUndo(deck_id)]);
    assert!(!state.importing());
    assert_eq!(
        names(&state),
        Some((vec!["Sol Ring".to_owned(), "Opt".to_owned()], Vec::new()))
    );
}

#[test]
fn only_unresolved_lines_keep_undo() {
    let (mut state, _) = opened();
    let ticket = send(&mut state, "x");
    let effects = state.update(Action::Imported {
        ticket,
        result: result(&[], &["Nope"]),
    });
    assert_eq!(effects, NONE);
    assert_eq!(names(&state), Some((Vec::new(), vec!["Nope".to_owned()])));
}

#[test]
fn an_import_that_only_sets_the_format_or_commander_clears_undo() {
    let format = ImportDeckCardsResult {
        format_set: Some(zwipe_core::domain::deck::Format::Commander),
        ..ImportDeckCardsResult::default()
    };
    let commander = ImportDeckCardsResult {
        commanders_set: vec!["Tymna the Weaver".to_owned()],
        ..ImportDeckCardsResult::default()
    };
    for (what, set) in [("format", format), ("commander", commander)] {
        let (mut state, deck_id) = opened();
        let _ = state.update(Action::PickSource(Source::Archidekt));
        let ticket = send(&mut state, "https://archidekt.com/decks/1");
        let effects = state.update(Action::Imported {
            ticket,
            result: set,
        });
        assert_eq!(effects, [Effect::ClearUndo(deck_id)], "only the {what} set");
    }
}

#[test]
fn the_count_line_counts_cards_singular_and_plural() {
    let line = |imported: &[&str], failed: &[&str]| count_line(&result(imported, failed));
    assert_eq!(line(&[], &[]), "No cards found");
    assert_eq!(line(&[], &["Nope"]), "1 card failed");
    assert_eq!(line(&["A", "B", "C"], &[]), "Imported 3 cards");
    assert_eq!(line(&["A"], &["B", "C"]), "Imported 1, 2 failed");
}

/// Imports `sent` with `mode`, landing `imported` and `failed`, and returns what Again hands back.
fn again_after(
    source: Source,
    mode: ImportMode,
    sent: &str,
    failed: &[&str],
) -> (State, Vec<Effect>) {
    let (mut state, _) = opened();
    let _ = state.update(Action::PickSource(source));
    let _ = state.update(Action::PickMode(mode));
    let ticket = match submit(&mut state, sent).as_slice() {
        [Effect::ConfirmReplace(_)] => match state.update(Action::ConfirmReplace).as_slice() {
            [
                Effect::ImportDeckCards { ticket, .. } | Effect::ImportArchidektDeck { ticket, .. },
            ] => *ticket,
            other => panic!("expected one import, got {other:?}"),
        },
        [Effect::ImportDeckCards { ticket, .. } | Effect::ImportArchidektDeck { ticket, .. }] => {
            *ticket
        }
        other => panic!("expected one import, got {other:?}"),
    };
    let _ = state.update(Action::Imported {
        ticket,
        result: result(&["Opt"], failed),
    });
    let effects = state.update(Action::Again);
    (state, effects)
}

#[test]
fn again_holds_only_the_failed_lines_as_typed() {
    let sent = "2 Sol Ring (C21) 263\n1 Opt\n3x lightning bolt\nSol Ringer\n1 Nope *F*";
    let (state, effects) = again_after(
        Source::Text,
        ImportMode::Add,
        sent,
        &["Sol Ring", "Lightning Bolt", "Nope"],
    );
    assert_eq!(
        effects,
        [Effect::Refill(
            "2 Sol Ring (C21) 263\n3x lightning bolt\n1 Nope *F*".to_owned()
        )]
    );
    assert!(state.result().is_none(), "the form is back");
}

#[test]
fn again_keeps_the_heading_over_a_failed_line() {
    let again = |sent: &str| {
        let failed = ["Durres", "Nope", "Nada"];
        let (_, effects) = again_after(Source::Text, ImportMode::Add, sent, &failed);
        effects
    };
    let refill = |text: &str| [Effect::Refill(text.to_owned())];

    assert_eq!(
        again("Mainboard\n2 Forest\nSideboard\n1 Opt\n2 Durres\n1 Nope"),
        refill("Sideboard\n2 Durres\n1 Nope"),
        "one heading over both, and none for the mainboard"
    );
    assert_eq!(
        again("Deck\n1 Nope\n// Maybeboard\n1 Opt\nSideboard:\n2 Durres"),
        refill("1 Nope\nSideboard:\n2 Durres"),
        "a heading with nothing failed under it stays out"
    );
    assert_eq!(
        again("Sideboard\n2 Durres\nDeck\n1 Nope\nSB: 1 Nada"),
        refill("Sideboard\n2 Durres\nDeck\n1 Nope\nSB: 1 Nada"),
        "the mainboard's heading comes back after another board's"
    );
}

#[test]
fn again_after_a_replace_comes_back_on_add_so_the_cards_in_stay() {
    let (state, _) = again_after(Source::Text, ImportMode::Replace, "1 Nope", &["Nope"]);
    assert_eq!(state.mode(), ImportMode::Add);
}

#[test]
fn again_after_a_link_writes_each_failed_card_on_the_decklist() {
    let (state, effects) = again_after(
        Source::Archidekt,
        ImportMode::Add,
        "https://archidekt.com/decks/1",
        &["Nope", "Nada"],
    );
    assert_eq!(effects, [Effect::Refill("1 Nope\n1 Nada".to_owned())]);
    assert_eq!(state.source(), Source::Text);
}

#[test]
fn again_reads_the_source_that_was_sent() {
    let again = |sent_as: Source, sent: &str, picked: Source| {
        let (mut state, _) = opened();
        let _ = state.update(Action::PickSource(sent_as));
        let ticket = send(&mut state, sent);
        let _ = state.update(Action::PickSource(picked));
        let _ = state.update(Action::Imported {
            ticket,
            result: result(&[], &["Nope"]),
        });
        state.update(Action::Again)
    };

    assert_eq!(
        again(Source::Text, "2 Nope", Source::Archidekt),
        [Effect::Refill("2 Nope".to_owned())],
        "a decklist's own line, though From says Archidekt by then"
    );
    assert_eq!(
        again(
            Source::Archidekt,
            "https://archidekt.com/decks/1",
            Source::Text
        ),
        [Effect::Refill("1 Nope".to_owned())],
        "a link's failed card by name, though From says Text by then"
    );
}

#[test]
fn again_without_results_does_nothing() {
    let (mut state, _) = opened();
    assert_eq!(state.update(Action::Again), NONE);
}

#[test]
fn opening_again_after_a_run_starts_over_with_the_picks_kept() {
    let (mut state, deck_id) = opened();
    let _ = state.update(Action::PickBoard(Board::Side));
    let ticket = send(&mut state, "1 Opt");
    let _ = state.update(Action::Imported {
        ticket,
        result: result(&["Opt"], &[]),
    });
    assert_eq!(
        state.update(Action::Open(deck_id)),
        [Effect::Refill(String::new())],
        "the hint is offered once"
    );
    assert!(state.result().is_none());
    assert_eq!(state.board(), Board::Side);
}

#[test]
fn a_bad_link_shows_under_the_field_until_the_link_changes() {
    let (mut state, _) = opened();
    let _ = state.update(Action::PickSource(Source::Archidekt));
    let ticket = send(&mut state, "https://archidekt.com/nope");
    let _ = state.update(Action::Failed {
        ticket,
        on_field: Some("Couldn't read a deck from that link".to_owned()),
    });
    assert_eq!(
        state.field_error(),
        Some("Couldn't read a deck from that link")
    );
    let _ = state.update(Action::Edited);
    assert_eq!(state.field_error(), None);
}

#[test]
fn a_new_submit_or_source_clears_the_field_error() {
    let (mut state, _) = opened();
    let _ = state.update(Action::PickSource(Source::Archidekt));
    let bad = |state: &mut State, input: &str| {
        let ticket = send(state, input);
        let _ = state.update(Action::Failed {
            ticket,
            on_field: Some("bad".to_owned()),
        });
    };
    bad(&mut state, "a");
    let _ = send(&mut state, "b");
    assert_eq!(state.field_error(), None, "a new submit");
    let (mut state, _) = opened();
    let _ = state.update(Action::PickSource(Source::Archidekt));
    bad(&mut state, "a");
    let _ = state.update(Action::PickSource(Source::Text));
    assert_eq!(state.field_error(), None, "a new source");
}

#[test]
fn a_new_import_clears_the_last_result() {
    let (mut state, _) = opened();
    let ticket = send(&mut state, "x");
    let _ = state.update(Action::Imported {
        ticket,
        result: result(&["Opt"], &[]),
    });
    let _ = send(&mut state, "y");
    assert!(state.result().is_none());
}

#[test]
fn a_gone_deck_leaves_for_the_deck_list() {
    let (mut state, _) = opened();
    let ticket = send(&mut state, "x");
    assert_eq!(state.update(Action::Gone { ticket }), [Effect::DeckGone]);
    assert!(!state.importing());
}

#[test]
fn a_failed_import_leaves_no_result_and_takes_another_submit() {
    let (mut state, _) = opened();
    let ticket = send(&mut state, "x");
    assert_eq!(
        state.update(Action::Failed {
            ticket,
            on_field: None
        }),
        NONE
    );
    assert!(!state.importing());
    assert!(state.result().is_none());
    assert!(state.can_submit("x"));
}

#[test]
fn a_late_reply_is_ignored() {
    let (mut state, _) = opened();
    let older = send(&mut state, "x");
    let _ = state.update(Action::Failed {
        ticket: older,
        on_field: None,
    });
    let newer = send(&mut state, "y");
    let late = state.update(Action::Imported {
        ticket: older,
        result: result(&["Opt"], &[]),
    });
    assert_eq!(late, NONE);
    assert!(state.importing(), "the older reply ended the newer import");
    assert_eq!(
        state.update(Action::Failed {
            ticket: older,
            on_field: None
        }),
        NONE
    );
    assert!(state.importing());
    let _ = state.update(Action::Failed {
        ticket: newer,
        on_field: None,
    });
    assert!(!state.importing());
}

#[test]
fn a_reply_after_it_landed_is_ignored() {
    let (mut state, _) = opened();
    let ticket = send(&mut state, "x");
    let _ = state.update(Action::Imported {
        ticket,
        result: result(&["Opt"], &[]),
    });
    assert_eq!(
        state.update(Action::Failed {
            ticket,
            on_field: None
        }),
        NONE
    );
    assert!(
        state.result().is_some(),
        "a repeat reply cleared the result"
    );
}

#[test]
fn a_result_that_landed_while_shut_shows_on_opening() {
    let (mut state, deck_id) = opened();
    let ticket = send(&mut state, "1 Nope");
    let _ = state.update(Action::Shut);
    let _ = state.update(Action::Imported {
        ticket,
        result: result(&[], &["Nope"]),
    });
    assert_eq!(state.update(Action::Open(deck_id)), NONE);
    assert_eq!(
        names(&state),
        Some((Vec::new(), vec!["Nope".to_owned()])),
        "the failed name shows"
    );

    let _ = state.update(Action::Shut);
    assert_eq!(
        state.update(Action::Open(deck_id)),
        [Effect::Refill(String::new())]
    );
    assert!(state.result().is_none(), "seen once, it starts over");
}

#[test]
fn a_result_that_lands_after_the_drawer_opens_again_is_seen() {
    let (mut state, deck_id) = opened();
    let ticket = send(&mut state, "1 Nope");
    let _ = state.update(Action::Shut);
    let _ = state.update(Action::Open(deck_id));
    let _ = state.update(Action::Imported {
        ticket,
        result: result(&[], &["Nope"]),
    });
    assert!(state.result().is_some());

    let _ = state.update(Action::Shut);
    let _ = state.update(Action::Open(deck_id));
    assert!(state.result().is_none(), "seen once, it starts over");
}

#[test]
fn a_lost_answer_clears_undo_and_frees_the_form() {
    let (mut state, deck_id) = opened();
    let ticket = send(&mut state, "1 Sol Ring");
    assert_eq!(
        state.update(Action::Lost { ticket }),
        [Effect::ClearUndo(deck_id)]
    );
    assert!(!state.importing());
    assert!(state.can_submit("1 Sol Ring"), "the form takes another try");
    assert_eq!(state.update(Action::Lost { ticket }), NONE, "a repeat");
}

#[test]
fn a_lost_answer_to_an_older_import_changes_nothing() {
    let (mut state, _) = opened();
    let older = send(&mut state, "1 Sol Ring");
    let _ = state.update(Action::Lost { ticket: older });
    let _ = send(&mut state, "1 Opt");
    assert_eq!(state.update(Action::Lost { ticket: older }), NONE);
    assert!(state.importing(), "the newer import is still out");
}
