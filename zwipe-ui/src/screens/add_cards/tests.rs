use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_core::domain::card::search_card::card_filter::card_sort_key::CardSortKey;
use zwipe_core::domain::card::search_card::card_type::CardType;
use zwipe_core::domain::deck::{Format, Quantity};

use super::*;
use crate::filter::draft::{self, ResetRule};
use crate::filter::seeded::excludes_lands;
use crate::test_support::{card, deck, deck_profile};
use crate::write_repeat;

/// No effects.
const NOTHING: [Effect; 0] = [];

/// A commander deck holding `names` on the main board, with its commander in the command zone.
fn commander_deck(names: &[&str]) -> Deck {
    let commander = card("Commander");
    let mut profile = deck_profile("Build");
    profile.format = Some(Format::Commander);
    profile.commander_id = Some(commander.scryfall_data.id);
    let mut built = deck(profile, names.iter().map(|n| card(n)).collect());
    built.command_zone_cards = vec![commander];
    built
}

/// A deck with no format and no commander, which Search serves only with a filter.
fn pile_deck() -> Deck {
    deck(deck_profile("Pile"), Vec::new())
}

/// A land card.
fn land(name: &str) -> Card {
    let mut c = card(name);
    c.scryfall_data.type_line = Some("Basic Land — Forest".to_owned());
    c
}

/// A page of `cards`, synergy applied.
fn page(cards: Vec<Card>) -> HttpDeckCardSearch {
    HttpDeckCardSearch {
        cards,
        synergy_applied: true,
        related_from: None,
    }
}

/// The ticket of the first request in `effects`.
fn ticket_of(effects: &[Effect]) -> Ticket {
    effects
        .iter()
        .find_map(|e| {
            if let Effect::FetchDeck { ticket, .. }
            | Effect::RefreshMaybeboard { ticket, .. }
            | Effect::Search { ticket, .. }
            | Effect::LoadMore { ticket, .. }
            | Effect::AddCard { ticket, .. }
            | Effect::PromoteCard { ticket, .. }
            | Effect::TakeUndo { ticket, .. }
            | Effect::UndoAdd { ticket, .. }
            | Effect::UndoPromote { ticket, .. } = e
            {
                Some(*ticket)
            } else {
                None
            }
        })
        .unwrap_or_else(|| panic!("no request in {effects:?}"))
}

/// Whether `effects` starts a search from the top.
fn has_search(effects: &[Effect]) -> bool {
    effects.iter().any(|e| matches!(e, Effect::Search { .. }))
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

/// The words of the toasts in `effects`.
fn words(effects: &[Effect]) -> Vec<String> {
    toasts(effects).into_iter().map(|t| t.text).collect()
}

/// The name of the card on top.
fn top(state: &State) -> Option<String> {
    state.current().map(|c| c.scryfall_data.name.clone())
}

/// A state that sent `Load` and took in `built`, with the effects of taking it in.
fn with_deck(built: &Deck) -> (State, Vec<Effect>) {
    let mut state = State::new();
    let effects = state.update(Action::Load {
        deck_id: built.deck_profile.id,
        filter: None,
        parked: None,
    });
    let ticket = ticket_of(&effects);
    let effects = state.update(Action::DeckLoaded {
        ticket,
        deck: Box::new(built.clone()),
    });
    (state, effects)
}

/// Sends [`Action::TopShown`] for the pile held behind the ghost, as the client does once its top card's image is on screen.
fn shown(state: &mut State) {
    if let Some(ticket) = state.revealing() {
        assert_eq!(state.update(Action::TopShown { ticket }), NOTHING);
    }
}

/// A commander deck's screen serving `served`, the client having applied the seeded filter and shown its top card.
fn serving(served: &[Card]) -> State {
    serving_on(&commander_deck(&[]), served)
}

/// [`serving`] on `built`.
fn serving_on(built: &Deck, served: &[Card]) -> State {
    let (mut state, _) = with_deck(built);
    let effects = state.update(Action::Filter(state.filter().clone()));
    let ticket = ticket_of(&effects);
    let effects = state.update(Action::Searched {
        ticket,
        page: page(served.to_vec()),
    });
    assert!(toasts(&effects).is_empty(), "{effects:?}");
    shown(&mut state);
    state
}

#[test]
fn load_offers_the_hint_fetches_the_deck_and_waits_for_a_filter() {
    let built = commander_deck(&[]);
    let mut state = State::new();
    assert_eq!(state.pile(), Pile::Empty);
    let effects = state.update(Action::Load {
        deck_id: built.deck_profile.id,
        filter: None,
        parked: None,
    });
    assert!(matches!(
        effects.as_slice(),
        [
            Effect::OfferHint(OneTimeHint::AddDeckCards),
            Effect::FetchDeck { .. },
            Effect::StopEnter(Source::Search),
            Effect::EaseImages,
        ]
    ));
    assert!(!state.is_deck_loaded());
    let again = state.update(Action::Load {
        deck_id: built.deck_profile.id,
        filter: None,
        parked: None,
    });
    assert!(
        !again.iter().any(|e| matches!(e, Effect::OfferHint(_))),
        "the hint is offered once per visit"
    );
}

#[test]
fn a_remembered_filter_searches_before_the_deck_is_in() {
    let mut state = State::new();
    let effects = state.update(Action::Load {
        deck_id: Uuid::new_v4(),
        filter: Some(CardQueryBuilder::with_name_contains("elf")),
        parked: None,
    });
    assert!(has_search(&effects));
    assert_eq!(state.pile(), Pile::Loading);
}

#[test]
fn the_deck_seeds_the_filter_and_serves_an_empty_stack() {
    let (state, effects) = with_deck(&commander_deck(&["Elf"]));
    let [Effect::SetFilter(filter), Effect::Rerun] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert!(filter.synergy(), "a commander deck starts in synergy");
    assert_eq!(
        filter.legalities_contains_any(),
        Some(&["commander".to_owned()][..])
    );
    assert!(state.shows_synergy());
    assert!(!state.shows_dot(filter), "deck context is no user filter");
    assert!(state.validates_apply());
}

#[test]
fn a_remembered_filter_keeps_its_synergy_pick() {
    let built = commander_deck(&[]);
    let mut state = State::new();
    let effects = state.update(Action::Load {
        deck_id: built.deck_profile.id,
        filter: Some(CardQueryBuilder::with_name_contains("elf")),
        parked: None,
    });
    let ticket = ticket_of(&effects);
    let _searching = state.update(Action::DeckLoaded {
        ticket,
        deck: Box::new(built),
    });
    assert!(!state.filter().synergy());
}

#[test]
fn lands_stop_once_the_deck_meets_its_target() {
    let mut built = commander_deck(&[]);
    built.deck_profile.land_target = Some(1);
    built = deck(built.deck_profile.clone(), vec![land("Forest")]);
    let (state, _) = with_deck(&built);
    assert_eq!(
        state.filter().card_type_excludes_any(),
        Some(&[CardType::Land][..])
    );
}

#[test]
fn search_asks_for_a_filter_when_it_has_nothing_to_serve() {
    let (mut state, _) = with_deck(&pile_deck());
    let effects = state.update(Action::Filter(state.filter().clone()));
    assert!(!has_search(&effects));
    assert_eq!(toasts(&effects), []);
    assert_eq!(state.ghost_note(), Some(TRY_A_FILTER));
    assert_eq!(state.pile(), Pile::Empty);
}

#[test]
fn a_search_serves_cards_the_deck_does_not_hold() {
    let built = commander_deck(&["Elf"]);
    let held = built.entries[0].card.clone();
    let (mut state, _) = with_deck(&built);
    let effects = state.update(Action::Filter(state.filter().clone()));
    assert_eq!(state.pile(), Pile::Loading);
    let ticket = ticket_of(&effects);
    let _served = state.update(Action::Searched {
        ticket,
        page: page(vec![held, card("Bear")]),
    });
    shown(&mut state);
    assert_eq!(state.pile(), Pile::Cards);
    assert_eq!(top(&state).as_deref(), Some("Bear"));
    assert_eq!(state.window().len(), 1);
    assert_eq!(
        state.printing_card().map(|c| c.scryfall_data.name.as_str()),
        Some("Bear")
    );
}

#[test]
fn the_entries_hold_the_main_board_then_the_maybeboard() {
    let mut built = commander_deck(&["Maybe", "Elf"]);
    built.entries[0].deck_card.board = Board::Maybeboard;
    let (state, _) = with_deck(&built);
    let names: Vec<&str> = state
        .entries()
        .map(|e| e.card.scryfall_data.name.as_str())
        .collect();
    assert_eq!(names, ["Elf", "Maybe"]);
    assert_eq!(State::default().entries().count(), 0, "no deck yet");
}

#[test]
fn an_empty_search_says_why_on_the_ghost_alone() {
    let (mut state, _) = with_deck(&commander_deck(&[]));
    let effects = state.update(Action::Filter(state.filter().clone()));
    let ticket = ticket_of(&effects);
    let effects = state.update(Action::Searched {
        ticket,
        page: page(Vec::new()),
    });
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::PileEnd {
            kind: PileEndKind::Empty,
            synergy: true,
            ..
        }
    )));
    assert!(
        toasts(&effects).is_empty(),
        "the ghost says it, not a toast: {effects:?}"
    );
    assert_eq!(state.pile(), Pile::Empty);
    assert_eq!(
        state.ghost_note(),
        Some(NO_CARDS_MATCH),
        "the ghost says why"
    );
    assert_eq!(
        state.ghost_synergy_note(),
        Some("Synergy is on"),
        "and that Synergy may be the reason"
    );

    let effects = state.update(Action::Filter(state.filter().clone()));
    assert_eq!(state.pile(), Pile::Loading);
    assert_eq!(state.ghost_note(), None, "no note while the search runs");
    let ticket = ticket_of(&effects);
    let _ = state.update(Action::Searched {
        ticket,
        page: page(vec![card("Bear")]),
    });
    assert_eq!(state.ghost_note(), None, "cards on show");
}

#[test]
fn nothing_to_serve_says_try_a_filter_on_the_ghost_as_well() {
    for built in [pile_deck(), deck(deck_profile("No format"), Vec::new())] {
        let (mut state, _) = with_deck(&built);
        let effects = state.update(Action::Filter(state.filter().clone()));
        assert!(!has_search(&effects));
        assert_eq!(state.pile(), Pile::Empty);
        assert_eq!(state.ghost_note(), Some(TRY_A_FILTER), "{built:?}");
        assert_eq!(state.ghost_synergy_note(), None);
    }
}

#[test]
fn a_filter_that_searches_takes_try_a_filter_off_the_ghost() {
    let (mut state, _) = with_deck(&pile_deck());
    let _asked = state.update(Action::Filter(state.filter().clone()));
    let effects = state.update(Action::Filter(CardQueryBuilder::with_name_contains("elf")));
    assert!(has_search(&effects));
    assert_eq!(state.ghost_note(), None);
    let _ = state.update(Action::Searched {
        ticket: ticket_of(&effects),
        page: page(Vec::new()),
    });
    assert_eq!(state.ghost_note(), Some(NO_CARDS_MATCH));
}

#[test]
fn the_ghost_has_no_note_before_a_search() {
    let (state, _) = with_deck(&commander_deck(&[]));
    assert_eq!(state.ghost_note(), None);
}

#[test]
fn promo_alone_searches_on_a_deck_with_no_format() {
    let (mut state, _) = with_deck(&deck(deck_profile("No format"), Vec::new()));
    let mut promo = state.filter().clone();
    promo.set_promo(true);
    let effects = state.update(Action::Filter(promo));
    assert!(has_search(&effects), "Is promo alone searches: {effects:?}");
}

#[test]
fn digital_alone_searches_on_a_deck_with_no_format() {
    let (mut state, _) = with_deck(&deck(deck_profile("No format"), Vec::new()));
    let mut digital = state.filter().clone();
    digital.set_digital(true);
    let effects = state.update(Action::Filter(digital));
    assert!(
        has_search(&effects),
        "Is digital alone searches: {effects:?}"
    );
}

#[test]
fn a_config_only_filter_searches_and_an_empty_reply_says_no_cards_match() {
    let mut profile = deck_profile("Modern");
    profile.format = Some(Format::Modern);
    let (mut state, _) = with_deck(&deck(profile, Vec::new()));
    let mut promo = state.filter().clone();
    promo.set_promo(true);
    let effects = state.update(Action::Filter(promo));
    assert!(has_search(&effects), "Is promo alone searches: {effects:?}");
    let _ = state.update(Action::Searched {
        ticket: ticket_of(&effects),
        page: page(Vec::new()),
    });
    assert_eq!(state.ghost_note(), Some(NO_CARDS_MATCH));
    assert_eq!(
        state.ghost_synergy_note(),
        None,
        "no Synergy without a commander"
    );
}

#[test]
fn a_late_search_reply_is_ignored() {
    let (mut state, _) = with_deck(&commander_deck(&[]));
    let older = ticket_of(&state.update(Action::Filter(state.filter().clone())));
    let newer = ticket_of(&state.update(Action::Filter(state.filter().clone())));
    let effects = state.update(Action::Searched {
        ticket: older,
        page: page(vec![card("Old")]),
    });
    assert_eq!(effects, NOTHING);
    assert_eq!(state.pile(), Pile::Loading, "the newer search still runs");
    let _served = state.update(Action::Searched {
        ticket: newer,
        page: page(vec![card("New")]),
    });
    shown(&mut state);
    assert_eq!(top(&state).as_deref(), Some("New"));
}

#[test]
fn a_gone_deck_is_replaced_by_the_deck_list() {
    let built = commander_deck(&[]);
    let mut state = State::new();
    let effects = state.update(Action::Load {
        deck_id: built.deck_profile.id,
        filter: None,
        parked: None,
    });
    let Some(Effect::FetchDeck { ticket, .. }) = effects.get(1) else {
        panic!("the deck is fetched: {effects:?}");
    };
    assert_eq!(
        state.update(Action::Gone { ticket: *ticket }),
        [Effect::Replace(Destination::DeckList)]
    );
    assert!(!state.is_deck_loaded());
}

#[test]
fn a_failed_search_stops_loading() {
    let (mut state, _) = with_deck(&commander_deck(&[]));
    let ticket = ticket_of(&state.update(Action::Filter(state.filter().clone())));
    assert_eq!(state.update(Action::Failed { ticket }), NOTHING);
    assert_eq!(state.pile(), Pile::Empty);
    assert!(state.load_failed(), "the pile says it failed, with a Retry");
    assert_eq!(state.ghost_note(), None);

    let effects = state.update(Action::Retry);
    assert!(has_search(&effects), "Retry searches again: {effects:?}");
    assert!(!state.load_failed(), "the skeleton while it runs");
    let _ = state.update(Action::Searched {
        ticket: ticket_of(&effects),
        page: page(vec![card("Bear")]),
    });
    assert!(!state.load_failed());
    assert_eq!(state.update(Action::Retry), NOTHING, "nothing failed");
}

#[test]
fn a_failed_deck_fetch_comes_back_on_retry() {
    let deck_id = Uuid::new_v4();
    let mut state = State::new();
    let effects = state.update(Action::Load {
        deck_id,
        filter: None,
        parked: None,
    });
    let deck_ticket = effects
        .iter()
        .find_map(|e| {
            if let Effect::FetchDeck { ticket, .. } = e {
                Some(*ticket)
            } else {
                None
            }
        })
        .unwrap();
    let search = effects.iter().find_map(|e| {
        if let Effect::Search { ticket, .. } = e {
            Some(*ticket)
        } else {
            None
        }
    });
    let _ = state.update(Action::Failed {
        ticket: deck_ticket,
    });
    if let Some(ticket) = search {
        let _ = state.update(Action::Failed { ticket });
    }
    assert!(state.load_failed(), "no deck and no cards");
    let effects = state.update(Action::Retry);
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::FetchDeck { .. })),
        "the deck goes again: {effects:?}"
    );
    assert_eq!(
        has_search(&effects),
        search.is_some(),
        "and the search, if it had gone out"
    );
}

#[test]
fn warming_toasts_once_until_synergy_applies_again() {
    let (mut state, _) = with_deck(&commander_deck(&[]));
    let mut cold = page(vec![card("A")]);
    cold.synergy_applied = false;
    for expected in [1, 0] {
        let ticket = ticket_of(&state.update(Action::Filter(state.filter().clone())));
        let effects = state.update(Action::Searched {
            ticket,
            page: cold.clone(),
        });
        assert_eq!(
            words(&effects)
                .iter()
                .filter(|w| *w == SYNERGY_WARMING)
                .count(),
            expected
        );
    }
}

#[test]
fn the_first_related_card_on_top_says_synergy_is_spent() {
    let (mut state, _) = with_deck(&commander_deck(&[]));
    let ticket = ticket_of(&state.update(Action::Filter(state.filter().clone())));
    let effects = state.update(Action::Searched {
        ticket,
        page: HttpDeckCardSearch {
            cards: vec![card("Pick"), card("Like")],
            synergy_applied: true,
            related_from: Some(1),
        },
    });
    assert_eq!(words(&effects), Vec::<String>::new());
    let effects = state.update(Action::Swipe(Direction::Left));
    assert_eq!(
        words(&effects).last().map(String::as_str),
        Some(SYNERGY_SPENT)
    );
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::PileEnd {
            kind: PileEndKind::SynergyExhausted,
            ..
        }
    )));
    let back = state.update(Action::Undo);
    let again = state.update(Action::Swipe(Direction::Left));
    assert!(!words(&back).contains(&SYNERGY_SPENT.to_owned()));
    assert!(
        !words(&again).contains(&SYNERGY_SPENT.to_owned()),
        "once per stack"
    );
}

#[test]
fn a_left_swipe_skips_for_a_week() {
    let mut state = serving(&[card("A"), card("B")]);
    let effects = state.update(Action::Swipe(Direction::Left));
    assert!(matches!(effects.first(), Some(Effect::SkipCard { .. })));
    assert_eq!(toasts(&effects)[0], Toast::quick(ToastKind::Info, SKIPPED));
    assert_eq!(top(&state).as_deref(), Some("B"));
}

#[test]
fn a_right_swipe_adds_and_records_the_undo_once_it_lands() {
    let mut state = serving(&[card("A"), card("B")]);
    let effects = state.update(Action::Swipe(Direction::Right));
    let Some(Effect::AddCard { card, board, .. }) = effects.first() else {
        panic!("{effects:?}");
    };
    assert_eq!(*board, Board::Deck);
    assert_eq!(add_request(card, Board::Deck).board, None);
    assert_eq!(
        toasts(&effects)[0],
        Toast::quick(ToastKind::Success, ADDED_TO_DECK)
    );
    let card_id = card.scryfall_data.id;
    let ticket = ticket_of(&effects);
    let deck_card = Box::new(serving_deck_card(card));
    let effects = state.update(Action::Added { ticket, deck_card });
    assert!(matches!(
        effects.as_slice(),
        [Effect::RecordUndo {
            action: UndoAction::Added { card_id: id, .. },
            ..
        }] if *id == card_id
    ));
}

/// The deck card the server creates for `card`.
fn serving_deck_card(card: &Card) -> DeckCard {
    DeckCard {
        deck_id: Uuid::new_v4(),
        scryfall_data_id: card.scryfall_data.id,
        oracle_id: card.scryfall_data.oracle_id.unwrap_or_default(),
        quantity: Quantity::one(),
        board: Board::Deck,
        mvp_at: None,
        flagged: false,
        finish: zwipe_core::domain::card::card_finish::CardFinish::Nonfoil,
    }
}

#[test]
fn an_up_swipe_adds_to_the_maybeboard_which_the_maybeboard_source_shows() {
    let mut state = serving(&[card("A"), card("B")]);
    let effects = state.update(Action::Swipe(Direction::Up));
    let Some(Effect::AddCard { card, board, .. }) = effects.first() else {
        panic!("{effects:?}");
    };
    assert_eq!(*board, Board::Maybeboard);
    assert_eq!(
        add_request(card, Board::Maybeboard).board.as_deref(),
        Some("maybeboard")
    );
    assert_eq!(
        toasts(&effects),
        [Toast::quick(ToastKind::Info, ADDED_TO_MAYBEBOARD)]
    );
    let deck_card = Box::new(serving_deck_card(card));
    let _recorded = state.update(Action::Added {
        ticket: ticket_of(&effects),
        deck_card,
    });
    let _picked = state.update(Action::PickSource {
        source: Source::Maybeboard,
        remembered: None,
    });
    let _filtered = state.update(Action::Filter(state.filter().clone()));
    assert_eq!(top(&state).as_deref(), Some("A"));
}

#[test]
fn adds_toast_the_land_target_and_the_budget_bands() {
    let mut built = commander_deck(&[]);
    built.deck_profile.land_target = Some(1);
    built.deck_profile.price_target = Some(0.3);
    let (mut state, _) = with_deck(&built);
    let mut forest = land("Forest");
    forest.scryfall_data.prices.usd = Some("0.08".to_owned());
    let ticket = ticket_of(&state.update(Action::Filter(state.filter().clone())));
    let _served = state.update(Action::Searched {
        ticket,
        page: page(vec![forest, land("Swamp")]),
    });
    let effects = state.update(Action::Swipe(Direction::Right));
    assert_eq!(
        toasts(&effects),
        [Toast::normal(ToastKind::Info, "Land target reached (1)")],
        "one toast per action: the first of two equal bands, in place of the swipe's own line"
    );
    assert!(
        effects.contains(&Effect::Quiet(Toast::quick(
            ToastKind::Success,
            ADDED_TO_DECK
        ))),
        "the swipe's own words still go in the chip: {effects:?}"
    );
    let effects = state.update(Action::Swipe(Direction::Right));
    assert!(
        !words(&effects).iter().any(|w| w.starts_with("Land target")),
        "only the upward crossing toasts"
    );
}

#[test]
fn nearing_the_end_fetches_a_page_that_skips_what_the_stack_holds() {
    let cards: Vec<Card> = (0..6).map(|i| card(&format!("C{i}"))).collect();
    let mut state = serving(&cards);
    let effects = state.update(Action::Swipe(Direction::Left));
    let Some(Effect::LoadMore { ticket, .. }) = effects.last() else {
        panic!("{effects:?}");
    };
    let ticket = *ticket;
    let again = state.update(Action::Swipe(Direction::Left));
    assert!(
        !again.iter().any(|e| matches!(e, Effect::LoadMore { .. })),
        "one page at a time"
    );
    let _appended = state.update(Action::Searched {
        ticket,
        page: page(vec![cards[0].clone(), card("C6")]),
    });
    assert_eq!(state.window().len(), 5);
}

#[test]
fn an_empty_page_ends_the_results() {
    let mut state = serving(&[card("A")]);
    let effects = state.update(Action::Swipe(Direction::Left));
    assert_eq!(state.pile(), Pile::Loading, "the next page is on its way");
    let effects = state.update(Action::Searched {
        ticket: ticket_of(&effects[1..]),
        page: page(Vec::new()),
    });
    assert!(
        matches!(
            effects.as_slice(),
            [Effect::PileEnd {
                kind: PileEndKind::Empty,
                ..
            }]
        ),
        "the reply that ends the pile under the cursor leaves the saying to the ghost: {effects:?}"
    );
    assert_eq!(state.pile(), Pile::End);
    assert_eq!(state.end_spans(), Source::Search.end_note());
    let _back = state.update(Action::Undo);
    let effects = state.update(Action::Swipe(Direction::Left));
    assert!(
        !toasts(&effects).contains(&Toast::quick(ToastKind::Info, crate::stack::NO_CARDS_LEFT)),
        "the end's note says it, not a toast"
    );
}

#[test]
fn a_late_page_is_ignored_but_ends_loading() {
    let mut state = serving(&[card("A")]);
    let effects = state.update(Action::Swipe(Direction::Left));
    let page_ticket = ticket_of(&effects[1..]);
    let _refreshed = state.update(Action::Refresh);
    let effects = state.update(Action::Searched {
        ticket: page_ticket,
        page: page(vec![card("Stale")]),
    });
    assert_eq!(effects, NOTHING);
    assert_eq!(state.window().len(), 0);
}

#[test]
fn a_pile_whose_next_page_failed_offers_retry_at_its_end() {
    let mut state = serving(&[card("A")]);
    let effects = state.update(Action::Swipe(Direction::Left));
    let _failed = state.update(Action::Failed {
        ticket: ticket_of(&effects[1..]),
    });
    assert_eq!(state.load_failure(), Some(LOAD_FAILED));
    assert_eq!(state.pile(), Pile::Empty, "not the end of the pile");
    assert_eq!(state.ghost_note(), None);
    assert_eq!(state.end_spans(), []);

    let effects = state.update(Action::Retry);
    assert!(
        matches!(effects.as_slice(), [Effect::LoadMore { .. }]),
        "the page alone, not the search: {effects:?}"
    );
    assert_eq!(state.pile(), Pile::Loading);
    assert_eq!(state.load_failure(), None);
    let _landed = state.update(Action::Searched {
        ticket: ticket_of(&effects),
        page: page(vec![card("B")]),
    });
    assert_eq!(top(&state).as_deref(), Some("B"));

    let effects = state.update(Action::Swipe(Direction::Left));
    let _spent = state.update(Action::Searched {
        ticket: ticket_of(&effects[1..]),
        page: page(Vec::new()),
    });
    assert_eq!(state.pile(), Pile::End, "really out");
    assert_eq!(state.load_failure(), None);
    assert_eq!(state.update(Action::Retry), NOTHING);
}

#[test]
fn an_undo_from_a_failed_page_deals_the_card_and_its_swipe_asks_again() {
    let mut state = serving(&[card("A")]);
    let effects = state.update(Action::Swipe(Direction::Left));
    let _failed = state.update(Action::Failed {
        ticket: ticket_of(&effects[1..]),
    });
    let _back = state.update(Action::Undo);
    assert_eq!(state.pile(), Pile::Cards);
    assert_eq!(state.load_failure(), None, "a card is up");
    let effects = state.update(Action::Swipe(Direction::Left));
    assert!(effects.iter().any(|e| matches!(e, Effect::LoadMore { .. })));
    assert_eq!(state.pile(), Pile::Loading);
}

#[test]
fn a_failed_page_lets_the_next_one_go() {
    let cards: Vec<Card> = (0..7).map(|i| card(&format!("C{i}"))).collect();
    let mut state = serving(&cards);
    let effects = state.update(Action::Swipe(Direction::Left));
    let ticket = ticket_of(&effects[1..]);
    assert_eq!(state.update(Action::Failed { ticket }), NOTHING);
    let effects = state.update(Action::Swipe(Direction::Left));
    assert!(effects.iter().any(|e| matches!(e, Effect::LoadMore { .. })));
}

#[test]
fn the_stack_warns_near_its_cap_and_stops_at_it() {
    let cards: Vec<Card> = (0..MAX_CARDS_IN_STACK)
        .map(|i| card(&format!("C{i}")))
        .collect();
    let mut state = serving(&cards[..400]);
    let effects = state.update(Action::Swipe(Direction::Left));
    assert!(words(&effects).contains(&STACK_LIMIT_NEAR.to_owned()));
    let mut full = serving(&cards);
    for _ in 0..495 {
        let _swiped = full.update(Action::Swipe(Direction::Left));
    }
    let effects = full.update(Action::Swipe(Direction::Left));
    assert_eq!(
        toasts(&effects).last(),
        Some(&Toast::normal(ToastKind::Warning, STACK_LIMIT_REACHED))
    );
}

#[test]
fn undo_with_nothing_to_undo_says_so() {
    let mut state = serving(&[card("A")]);
    assert_eq!(
        toasts(&state.update(Action::Undo)),
        [Toast::normal(ToastKind::Info, NOTHING_TO_UNDO)]
    );
}

/// `state` after the filter is applied again, its search serves `served` and its top card shows.
fn refiltered(state: &mut State, served: &[Card]) {
    let effects = state.update(Action::Filter(state.filter().clone()));
    let ticket = ticket_of(&effects);
    let _served = state.update(Action::Searched {
        ticket,
        page: page(served.to_vec()),
    });
    shown(state);
}

#[test]
fn undo_reaches_a_skip_across_a_filter_change() {
    let mut state = serving(&[card("A"), card("B")]);
    let _skipped = state.update(Action::Swipe(Direction::Left));
    refiltered(&mut state, &[card("C")]);
    assert_eq!(top(&state).as_deref(), Some("C"));
    let effects = state.update(Action::Undo);
    assert_eq!(
        toasts(&effects),
        [Toast::quick(ToastKind::Info, UNDID_SKIP)]
    );
    assert_eq!(top(&state).as_deref(), Some("A"));
}

#[test]
fn undo_reaches_an_add_across_a_filter_change() {
    let mut state = serving(&[card("A"), card("B")]);
    let effects = state.update(Action::Swipe(Direction::Right));
    let Some(Effect::AddCard { card: added, .. }) = effects.first() else {
        panic!("{effects:?}");
    };
    let deck_card = Box::new(serving_deck_card(added));
    let _recorded = state.update(Action::Added {
        ticket: ticket_of(&effects),
        deck_card,
    });
    refiltered(&mut state, &[card("C")]);
    let effects = state.update(Action::Undo);
    assert!(
        effects.iter().any(|e| matches!(
            e,
            Effect::TakeUndo {
                claim: UndoClaim::Added { .. },
                ..
            }
        )),
        "{effects:?}"
    );
    assert_eq!(top(&state).as_deref(), Some("A"));
}

#[test]
fn a_filter_change_that_matches_nothing_still_says_no_cards_match() {
    let mut state = serving(&[card("A")]);
    let _skipped = state.update(Action::Swipe(Direction::Left));
    refiltered(&mut state, &[]);
    assert_eq!(state.pile(), Pile::Empty);
    assert!(state.ghost_note().is_some());
}

#[test]
fn undoing_a_skip_brings_the_card_back_from_the_left() {
    let mut state = serving(&[card("A"), card("B")]);
    let _skipped = state.update(Action::Swipe(Direction::Left));
    let effects = state.update(Action::Undo);
    assert!(matches!(
        effects.as_slice(),
        [
            Effect::Enter {
                pile: Source::Search,
                from: Direction::Left
            },
            Effect::UnskipCard { .. },
            Effect::Confirm(_),
        ]
    ));
    assert_eq!(
        toasts(&effects),
        [Toast::quick(ToastKind::Info, UNDID_SKIP)]
    );
    assert_eq!(top(&state).as_deref(), Some("A"));
}

#[test]
fn undoing_an_add_in_flight_parks_the_delete_for_its_reply() {
    let mut built = commander_deck(&[]);
    built.deck_profile.land_target = Some(1);
    let (mut state, _) = with_deck(&built);
    let ticket = ticket_of(&state.update(Action::Filter(state.filter().clone())));
    let _served = state.update(Action::Searched {
        ticket,
        page: page(vec![land("Forest"), card("B")]),
    });
    let effects = state.update(Action::Swipe(Direction::Right));
    let add = ticket_of(&effects);
    let undo = state.update(Action::Undo);
    assert_eq!(toasts(&undo), [Toast::quick(ToastKind::Success, UNDID_ADD)]);
    let effects = state.update(Action::Added {
        ticket: add,
        deck_card: Box::new(serving_deck_card(state.current().unwrap())),
    });
    assert!(matches!(
        effects.as_slice(),
        [Effect::DeleteUndoneAdd { .. }]
    ));
    let again = state.update(Action::Swipe(Direction::Right));
    assert!(
        words(&again).contains(&"Land target reached (1)".to_owned()),
        "the undo rewound the land count"
    );
}

/// A state that added its top card, the add landed, and the undo asked for the log entry.
fn claimed(board: Direction) -> (State, Ticket, Uuid) {
    let mut state = serving(&[card("A"), card("B")]);
    let effects = state.update(Action::Swipe(board));
    let Some(Effect::AddCard { card, .. }) = effects.first() else {
        panic!("{effects:?}");
    };
    let card_id = card.scryfall_data.id;
    let deck_card = Box::new(serving_deck_card(card));
    let _recorded = state.update(Action::Added {
        ticket: ticket_of(&effects),
        deck_card,
    });
    let effects = state.update(Action::Undo);
    let Some(Effect::TakeUndo { ticket, claim, .. }) = effects.last() else {
        panic!("{effects:?}");
    };
    assert_eq!(*claim, UndoClaim::Added { card_id });
    (state, *ticket, card_id)
}

#[test]
fn undoing_a_landed_add_deletes_it_with_its_log_entry() {
    let (mut state, ticket, card_id) = claimed(Direction::Right);
    let entry = UndoAction::Added {
        card_id,
        card_name: "A".to_owned(),
    };
    assert!(UndoClaim::Added { card_id }.matches(&entry));
    let effects = state.update(Action::Taken {
        ticket,
        taken: Some(entry),
    });
    let [
        Effect::UndoAdd {
            ticket,
            board: Board::Deck,
            ..
        },
    ] = effects.as_slice()
    else {
        panic!("{effects:?}");
    };
    let effects = state.update(Action::Landed { ticket: *ticket });
    assert_eq!(
        toasts(&effects),
        [Toast::quick(ToastKind::Success, UNDID_ADD)]
    );
}

#[test]
fn a_refused_skip_takes_back_its_undo_and_puts_the_card_back() {
    let mut state = serving(&[card("A"), card("B")]);
    let effects = state.update(Action::Swipe(Direction::Left));
    let Some(Effect::SkipCard { ticket, .. }) = effects.first() else {
        panic!("{effects:?}");
    };
    assert!(state.can_undo());
    let failed = state.update(Action::Failed { ticket: *ticket });
    assert_eq!(
        failed,
        [Effect::Quiet(Toast::quick(ToastKind::Error, NOT_SKIPPED))],
        "the chip says so; the client toasts the error"
    );
    assert!(!state.can_undo(), "nothing to undo");
    assert_eq!(top(&state).as_deref(), Some("A"), "the card is back on top");
}

#[test]
fn a_refused_add_takes_back_its_count_and_its_undo_and_puts_the_card_back() {
    let mut state = serving(&[card("A"), card("B")]);
    let before = state.fill();
    let effects = state.update(Action::Swipe(Direction::Right));
    assert_ne!(state.fill(), before, "the add counts at once");
    assert!(state.can_undo());
    let failed = state.update(Action::Failed {
        ticket: ticket_of(&effects),
    });
    assert_eq!(
        failed,
        [Effect::Quiet(Toast::quick(ToastKind::Error, NOT_ADDED))],
        "the chip says so; the client toasts the error"
    );
    assert_eq!(state.fill(), before, "the count goes back");
    assert!(!state.can_undo(), "nothing to undo");
    assert_eq!(top(&state).as_deref(), Some("A"), "the card is back on top");
}

#[test]
fn an_add_without_its_entry_but_still_held_is_deleted_anyway() {
    let (mut state, ticket, _) = claimed(Direction::Right);
    let effects = state.update(Action::Taken {
        ticket,
        taken: None,
    });
    assert!(matches!(effects.as_slice(), [Effect::UndoAdd { .. }]));
}

#[test]
fn an_undo_that_never_went_out_steps_forward_and_puts_the_entry_back() {
    let (mut state, ticket, card_id) = claimed(Direction::Right);
    let entry = UndoAction::Added {
        card_id,
        card_name: "A".to_owned(),
    };
    let effects = state.update(Action::Taken {
        ticket,
        taken: Some(entry.clone()),
    });
    let effects = state.update(Action::NotSent {
        ticket: ticket_of(&effects),
    });
    assert!(matches!(
        effects.as_slice(),
        [Effect::StopEnter(Source::Search), Effect::RecordUndo { action, .. }] if *action == entry
    ));
    assert_eq!(top(&state).as_deref(), Some("B"));
}

#[test]
fn a_failed_undo_leaves_the_add_and_its_entry() {
    let (mut state, ticket, card_id) = claimed(Direction::Up);
    let entry = UndoAction::Added {
        card_id,
        card_name: "A".to_owned(),
    };
    let effects = state.update(Action::Taken {
        ticket,
        taken: Some(entry.clone()),
    });
    let effects = state.update(Action::Failed {
        ticket: ticket_of(&effects),
    });
    assert!(matches!(
        effects.as_slice(),
        [Effect::StopEnter(Source::Search), Effect::RecordUndo { action, .. }] if *action == entry
    ));
    assert_eq!(top(&state).as_deref(), Some("B"), "the swipe is back");
}

#[test]
fn undo_on_the_first_card_is_refused() {
    let mut state = serving(&[card("A"), card("B")]);
    let _skipped = state.update(Action::Swipe(Direction::Left));
    let mut parked = state.parked().unwrap();
    parked.index = 0;
    let mut back = State::new();
    let _resumed = back.update(Action::Load {
        deck_id: state.deck_id().unwrap(),
        filter: Some(state.filter().clone()),
        parked: Some(Box::new(parked)),
    });
    assert_eq!(
        toasts(&back.update(Action::Undo)),
        [Toast::normal(ToastKind::Warning, NO_PREVIOUS_CARD)]
    );
    assert_eq!(
        words(&back.update(Action::Undo)),
        [NO_PREVIOUS_CARD],
        "the swipe stays for another try"
    );
}

#[test]
fn a_parked_stack_resumes_when_its_filter_matches() {
    let mut state = serving(&[card("A"), card("B")]);
    let _skipped = state.update(Action::Swipe(Direction::Left));
    let parked = state.parked().unwrap();
    assert_eq!(parked.index, 1);
    let mut back = State::new();
    let effects = back.update(Action::Load {
        deck_id: state.deck_id().unwrap(),
        filter: Some(state.filter().clone()),
        parked: Some(Box::new(parked.clone())),
    });
    assert!(!has_search(&effects));
    assert_eq!(top(&back).as_deref(), Some("B"));
    let mut other = State::new();
    let effects = other.update(Action::Load {
        deck_id: state.deck_id().unwrap(),
        filter: Some(CardQueryBuilder::with_name_contains("other")),
        parked: Some(Box::new(parked)),
    });
    assert!(has_search(&effects), "another filter searches again");
    assert!(State::new().parked().is_none());
}

#[test]
fn the_maybeboard_source_cycles_promotes_and_undoes() {
    let mut built = commander_deck(&["Main", "Maybe A", "Maybe B"]);
    built.entries[1].deck_card.board = Board::Maybeboard;
    built.entries[2].deck_card.board = Board::Maybeboard;
    let (mut state, _) = with_deck(&built);
    let effects = state.update(Action::PickSource {
        source: Source::Maybeboard,
        remembered: None,
    });
    assert!(matches!(
        effects.as_slice(),
        [
            Effect::ParkFilter {
                source: Source::Search,
                ..
            },
            Effect::SetFilter(_),
            Effect::StopEnter(Source::Maybeboard),
            Effect::Rerun,
        ]
    ));
    assert!(!state.shows_synergy());
    assert!(!state.validates_apply());
    let _filtered = state.update(Action::Filter(state.filter().clone()));
    assert_eq!(state.pile(), Pile::Cards);
    assert_eq!(top(&state).as_deref(), Some("Maybe A"));

    assert!(!state.takes_up(), "its cards are on the maybeboard already");
    assert_eq!(
        state.update(Action::Swipe(Direction::Up)),
        NOTHING,
        "a stray up swipe does nothing"
    );
    assert_eq!(top(&state).as_deref(), Some("Maybe A"));
    assert_eq!(
        toasts(&state.update(Action::Swipe(Direction::Left))),
        [Toast::quick(ToastKind::Info, SKIPPED)]
    );
    assert_eq!(top(&state).as_deref(), Some("Maybe B"));
    let effects = state.update(Action::Undo);
    assert!(words(&effects).contains(&UNDID_SKIP.to_owned()));

    let effects = state.update(Action::Swipe(Direction::Right));
    let [
        Effect::PromoteCard {
            ticket, card_id, ..
        },
        Effect::Confirm(toast),
    ] = effects.as_slice()
    else {
        panic!("{effects:?}");
    };
    assert_eq!(
        *toast,
        Toast::quick(ToastKind::Success, MOVED_TO_MAINBOARD).with_chip(MOVED_TO_MAINBOARD_CHIP)
    );
    assert_eq!(
        toast.chip_word(),
        "Added",
        "the chip says what it said before"
    );
    let card_id = *card_id;
    assert_eq!(top(&state).as_deref(), Some("Maybe B"));
    let effects = state.update(Action::Landed { ticket: *ticket });
    let [Effect::RecordUndo { action, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert!(
        UndoClaim::MovedBoard {
            card_id,
            from: Board::Maybeboard
        }
        .matches(action)
    );

    let effects = state.update(Action::Undo);
    let effects = state.update(Action::Taken {
        ticket: ticket_of(&effects),
        taken: Some(action.clone()),
    });
    assert_eq!(top(&state).as_deref(), Some("Maybe A"));
    let effects = state.update(Action::Landed {
        ticket: ticket_of(&effects),
    });
    assert_eq!(
        toasts(&effects),
        [Toast::quick(ToastKind::Success, UNDID_MOVE_TO_MAINBOARD)]
    );
}

#[test]
fn an_undo_promote_still_standing_without_its_entry_moves_it_back() {
    let mut built = commander_deck(&["Maybe"]);
    built.entries[0].deck_card.board = Board::Maybeboard;
    let (mut state, _) = with_deck(&built);
    let _picked = state.update(Action::PickSource {
        source: Source::Maybeboard,
        remembered: None,
    });
    let _filtered = state.update(Action::Filter(state.filter().clone()));
    let promoted = state.update(Action::Swipe(Direction::Right));
    let _landed = state.update(Action::Landed {
        ticket: ticket_of(&promoted),
    });
    // The entry aged out of the log, but the card is still off the maybeboard.
    let undo = state.update(Action::Undo);
    let effects = state.update(Action::Taken {
        ticket: ticket_of(&undo),
        taken: None,
    });
    assert!(matches!(effects.as_slice(), [Effect::UndoPromote { .. }]));
    let effects = state.update(Action::NotSent {
        ticket: ticket_of(&effects),
    });
    assert_eq!(effects, [Effect::StopEnter(Source::Maybeboard)]);
}

#[test]
fn an_undo_promote_finding_the_card_back_changes_nothing() {
    let mut built = commander_deck(&["Maybe"]);
    built.entries[0].deck_card.board = Board::Maybeboard;
    let (mut state, _) = with_deck(&built);
    let _picked = state.update(Action::PickSource {
        source: Source::Maybeboard,
        remembered: None,
    });
    let _filtered = state.update(Action::Filter(state.filter().clone()));
    let effects = state.update(Action::Swipe(Direction::Right));
    let promote = ticket_of(&effects);
    let _landed = state.update(Action::Landed { ticket: promote });
    let undo = state.update(Action::Undo);
    // The deck cards view's own Undo put the card back first.
    let _reloaded = {
        let refresh = state.update(Action::Refresh);
        state.update(Action::DeckLoaded {
            ticket: ticket_of(&refresh),
            deck: Box::new(built),
        })
    };
    let effects = state.update(Action::Taken {
        ticket: ticket_of(&undo),
        taken: None,
    });
    assert_eq!(
        effects,
        [
            Effect::StopEnter(Source::Maybeboard),
            Effect::Toast(Toast::quick(ToastKind::Info, ALREADY_CHANGED)),
        ]
    );
}

#[test]
fn switching_back_to_search_takes_its_fresh_default() {
    let (mut state, _) = with_deck(&commander_deck(&[]));
    let _picked = state.update(Action::PickSource {
        source: Source::Maybeboard,
        remembered: None,
    });
    assert!(state.filter().is_empty());
    let effects = state.update(Action::PickSource {
        source: Source::Search,
        remembered: None,
    });
    assert!(matches!(
        effects.first(),
        Some(Effect::ParkFilter {
            source: Source::Maybeboard,
            ..
        })
    ));
    assert!(state.filter().synergy());
    assert!(
        state
            .update(Action::PickSource {
                source: Source::Search,
                remembered: None,
            })
            .is_empty(),
        "the live source changes nothing"
    );
}

#[test]
fn synergy_toggles_and_reruns_with_no_toast_the_dock_button_already_says() {
    let (mut state, _) = with_deck(&commander_deck(&[]));
    let effects = state.update(Action::ToggleSynergy);
    let [Effect::SetFilter(filter), Effect::Rerun] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert!(!filter.synergy());
    let effects = state.update(Action::ToggleSynergy);
    let [Effect::SetFilter(filter), Effect::Rerun] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert!(filter.synergy());
}

#[test]
fn refresh_searches_again_without_explaining_an_empty_reply() {
    let mut state = serving(&[card("A")]);
    let effects = state.update(Action::Refresh);
    assert!(has_search(&effects));
    assert!(toasts(&effects).is_empty(), "nothing said until it lands");
    assert_eq!(state.pile(), Pile::Loading);
    let effects = state.update(Action::Searched {
        ticket: ticket_of(&effects),
        page: page(Vec::new()),
    });
    assert_eq!(
        toasts(&effects),
        [],
        "the stack shows the refresh, and an empty reply is not explained"
    );

    let (mut pile, _) = with_deck(&pile_deck());
    assert_eq!(
        toasts(&pile.update(Action::Refresh)),
        [Toast::quick(ToastKind::Warning, FILTER_EMPTY)]
    );
}

#[test]
fn the_maybeboard_says_refreshed_only_once_its_deck_lands() {
    let built = commander_deck(&[]);
    let (mut state, _) = with_deck(&built);
    let _picked = state.update(Action::PickSource {
        source: Source::Maybeboard,
        remembered: None,
    });
    let sent = state.update(Action::Refresh);
    assert!(toasts(&sent).is_empty(), "{sent:?}");
    let landed = state.update(Action::DeckLoaded {
        ticket: ticket_of(&sent),
        deck: Box::new(built),
    });
    assert_eq!(
        toasts(&landed),
        [Toast::quick(ToastKind::Info, MAYBEBOARD_REFRESHED)]
    );
}

#[test]
fn a_printing_pick_reskins_the_search_card() {
    let mut state = serving(&[card("A")]);
    let _swapped = state.update(Action::SwapPrinting(Box::new(card("A foil"))));
    assert_eq!(top(&state).as_deref(), Some("A foil"));
}

#[test]
fn back_returns_where_the_user_came_from() {
    assert_eq!(
        State::new().update(Action::Back),
        [Effect::Navigate(Destination::Previous)]
    );
}

#[test]
fn a_late_deck_reply_is_ignored() {
    let built = commander_deck(&[]);
    let mut state = State::new();
    let first = state.update(Action::Load {
        deck_id: built.deck_profile.id,
        filter: None,
        parked: None,
    });
    let _again = state.update(Action::Load {
        deck_id: built.deck_profile.id,
        filter: None,
        parked: None,
    });
    let effects = state.update(Action::DeckLoaded {
        ticket: ticket_of(&first),
        deck: Box::new(built),
    });
    assert_eq!(effects, NOTHING);
    assert!(!state.is_deck_loaded());
}

/// The maybeboard says it ran out only for a loaded deck, an empty stack and no filter to blame.
#[test]
fn the_maybeboard_end_needs_a_deck_an_empty_stack_and_no_ghost_note() {
    let mut built = commander_deck(&["Main", "Maybe A"]);
    built.entries[1].deck_card.board = Board::Maybeboard;
    let loaded = AddDeck::from_deck(&built);
    let empty: CardStack<MaybeboardAction> = CardStack::default();
    let mut dealing: CardStack<MaybeboardAction> = CardStack::default();
    dealing.replace(vec![card("Maybe A")]);
    let said = Source::Maybeboard.end_note();
    assert_eq!(maybeboard_end(Some(&loaded), &empty, None), said);
    assert!(maybeboard_end(None, &empty, None).is_empty(), "no deck yet");
    assert!(
        maybeboard_end(Some(&loaded), &dealing, None).is_empty(),
        "cards left"
    );
    assert!(
        maybeboard_end(Some(&loaded), &empty, Some(NO_CARDS_MATCH)).is_empty(),
        "the filter matched none"
    );
}

#[test]
fn the_maybeboard_pile_running_out_says_so_on_its_ghost() {
    let mut built = commander_deck(&["Main", "Maybe A"]);
    built.entries[1].deck_card.board = Board::Maybeboard;
    let (mut state, _) = with_deck(&built);
    let _ = state.update(Action::PickSource {
        source: Source::Maybeboard,
        remembered: None,
    });
    let _filtered = state.update(Action::Filter(state.filter().clone()));
    assert_eq!(state.pile(), Pile::Cards);
    assert!(state.end_spans().is_empty(), "cards left: nothing to say");
    let effects = state.update(Action::Swipe(Direction::Right));
    assert_eq!(state.pile(), Pile::Empty);
    assert!(
        !toasts(&effects).contains(&Toast::quick(ToastKind::Info, crate::stack::NO_CARDS_LEFT)),
        "the ghost says it, not a toast"
    );
    assert_eq!(
        state.end_spans(),
        [Span::Text("No cards left in the Maybeboard.".to_owned())]
    );
}

/// The names of the cards the swipe stack draws.
fn window_names(state: &State) -> Vec<String> {
    state
        .window()
        .iter()
        .map(|c| c.scryfall_data.name.clone())
        .collect()
}

/// Asserts that the pile `effects` asked for lands ghosted, with `served` drawn under the ghost and
/// no card described, and shows once the client says its top card is on screen.
fn lands_ghosted_then_shows(state: &mut State, effects: &[Effect], served: &[&str]) {
    assert!(has_search(effects), "{effects:?}");
    let ticket = ticket_of(effects);
    let _landed = state.update(Action::Searched {
        ticket,
        page: page(served.iter().map(|n| card(n)).collect()),
    });
    assert_eq!(state.pile(), Pile::Loading, "the new pile stays ghosted");
    assert_eq!(state.revealing(), Some(ticket));
    assert_eq!(
        window_names(state),
        served,
        "the stack is drawn under the ghost"
    );
    assert_eq!(top(state), None, "nothing describes a card the ghost hides");
    assert_eq!(state.printing_card(), None);

    assert_eq!(state.update(Action::TopShown { ticket }), NOTHING);
    assert_eq!(state.pile(), Pile::Cards);
    assert_eq!(state.revealing(), None);
    assert_eq!(top(state).as_deref(), served.first().copied());
}

#[test]
fn a_new_pile_stays_ghosted_until_its_top_card_shows() {
    let mut state = serving(&[card("Deadly Rollick"), card("Arabella")]);

    let mut narrowed = state.filter().clone();
    narrowed.set_name_contains("dra");
    let effects = state.update(Action::Filter(narrowed));
    lands_ghosted_then_shows(&mut state, &effects, &["Drakuseth", "Dragonlord"]);

    let effects = state.update(Action::Refresh);
    lands_ghosted_then_shows(&mut state, &effects, &["Drakuseth", "Zurgo"]);

    let toggled = state.update(Action::ToggleSynergy);
    assert!(toggled.contains(&Effect::Rerun), "{toggled:?}");
    let effects = state.update(Action::Filter(state.filter().clone()));
    lands_ghosted_then_shows(&mut state, &effects, &["Arabella", "Zurgo"]);
}

#[test]
fn only_the_live_pile_reveals() {
    let mut state = serving(&[card("A")]);
    let first = state.update(Action::Refresh);
    let older = ticket_of(&first);
    let second = state.update(Action::Refresh);
    let ticket = ticket_of(&second);
    let _landed = state.update(Action::Searched {
        ticket,
        page: page(vec![card("B"), card("C")]),
    });
    let _shown = state.update(Action::TopShown { ticket: older });
    assert_eq!(
        state.pile(),
        Pile::Loading,
        "an older pile's image changes nothing"
    );
    let _shown = state.update(Action::TopShown { ticket });
    assert_eq!(top(&state).as_deref(), Some("B"));
}

#[test]
fn an_empty_reply_skips_the_ghost_hold() {
    let mut state = serving(&[card("A")]);
    let effects = state.update(Action::Refresh);
    let _landed = state.update(Action::Searched {
        ticket: ticket_of(&effects),
        page: page(Vec::new()),
    });
    assert_eq!(state.revealing(), None);
    assert_eq!(state.pile(), Pile::Empty);
}

#[test]
fn undo_or_a_source_switch_ends_the_ghost_hold() {
    let mut state = serving(&[card("A")]);
    let _skipped = state.update(Action::Swipe(Direction::Left));
    let effects = state.update(Action::Refresh);
    let _landed = state.update(Action::Searched {
        ticket: ticket_of(&effects),
        page: page(vec![card("B")]),
    });
    let _undone = state.update(Action::Undo);
    assert_eq!(state.revealing(), None);
    assert_eq!(state.pile(), Pile::Cards);

    let effects = state.update(Action::Refresh);
    let _landed = state.update(Action::Searched {
        ticket: ticket_of(&effects),
        page: page(vec![card("B")]),
    });
    let _picked = state.update(Action::PickSource {
        source: Source::Maybeboard,
        remembered: None,
    });
    assert_eq!(state.revealing(), None);
}

/// A maybeboard of one card, "Maybe", on the Maybeboard source with its filter applied.
fn maybeboard_of_one() -> State {
    let mut built = commander_deck(&["Maybe"]);
    built.entries[0].deck_card.board = Board::Maybeboard;
    let (mut state, _) = with_deck(&built);
    let _picked = state.update(Action::PickSource {
        source: Source::Maybeboard,
        remembered: None,
    });
    let _filtered = state.update(Action::Filter(state.filter().clone()));
    state
}

/// Maybe starts blank, with none of the deck's defaults, so a blank filter has no x there and the
/// commander's own colors are the user's pick.
#[test]
fn a_blank_maybe_filter_is_none_and_the_deck_s_colors_picked_there_are_one() {
    let state = maybeboard_of_one();
    let blank = state.filter().clone();
    assert!(!state.filter_on(&blank) && !state.shows_dot(&blank));
    let own = state.context().colors.unwrap();
    let mut picked = blank;
    picked.set_color_identity_within(own);
    assert!(state.filter_on(&picked) && state.shows_dot(&picked));
}

/// Whether `effects` send or record anything for the move: its undo's move back, a claim on
/// the log, or a log entry.
fn moves(effects: &[Effect]) -> usize {
    effects
        .iter()
        .filter(|e| {
            matches!(
                e,
                Effect::UndoPromote { .. } | Effect::TakeUndo { .. } | Effect::RecordUndo { .. }
            )
        })
        .count()
}

#[test]
fn undoing_a_promote_still_out_waits_for_it_then_moves_it_back_once() {
    let mut state = maybeboard_of_one();
    let promoted = state.update(Action::Swipe(Direction::Right));
    let promote = ticket_of(&promoted);
    let undo = state.update(Action::Undo);
    assert_eq!(
        moves(&undo),
        0,
        "nothing goes out while the promote is out: {undo:?}"
    );
    assert_eq!(
        top(&state).as_deref(),
        Some("Maybe"),
        "the card is back at once"
    );
    let landed = state.update(Action::Landed { ticket: promote });
    assert!(
        matches!(landed.as_slice(), [Effect::UndoPromote { .. }]),
        "the promote landed: its undo sends the one move back and records nothing: {landed:?}"
    );
    let back = state.update(Action::Landed {
        ticket: ticket_of(&landed),
    });
    assert_eq!(
        toasts(&back),
        [Toast::quick(ToastKind::Success, UNDID_MOVE_TO_MAINBOARD)]
    );
}

#[test]
fn undoing_a_promote_that_then_fails_sends_nothing() {
    let mut state = maybeboard_of_one();
    let promoted = state.update(Action::Swipe(Direction::Right));
    let promote = ticket_of(&promoted);
    let _undo = state.update(Action::Undo);
    let failed = state.update(Action::Failed { ticket: promote });
    assert_eq!(
        moves(&failed),
        0,
        "the card never moved, so nothing moves it back: {failed:?}"
    );
    assert_eq!(top(&state).as_deref(), Some("Maybe"));
}

#[test]
fn a_promote_refused_after_its_undo_says_not_added() {
    let mut state = maybeboard_of_one();
    let promoted = state.update(Action::Swipe(Direction::Right));
    let _undo = state.update(Action::Undo);
    let refused = state.update(Action::Failed {
        ticket: ticket_of(&promoted),
    });
    assert_eq!(
        refused,
        [Effect::Quiet(Toast::quick(ToastKind::Error, NOT_ADDED))],
        "the chip gives up Added, as after a refused add"
    );
}

#[test]
fn an_undone_promote_refused_under_a_new_one_leaves_the_word_to_it() {
    let mut state = maybeboard_of_one();
    let first = state.update(Action::Swipe(Direction::Right));
    let _undo = state.update(Action::Undo);
    let _again = state.update(Action::Swipe(Direction::Right));
    assert_eq!(
        state.update(Action::Failed {
            ticket: ticket_of(&first),
        }),
        NOTHING
    );
}

/// A commander deck of one main deck card with `maybe` on the maybeboard.
fn deck_with_maybes(maybe: &[&str]) -> Deck {
    let mut built = commander_deck(&[&["Main"], maybe].concat());
    for entry in &mut built.entries[1..] {
        entry.deck_card.board = Board::Maybeboard;
    }
    built
}

/// `built`, dealing from Maybe.
fn dealing_maybes(built: &Deck) -> State {
    let (mut state, _) = with_deck(built);
    on_maybe(&mut state);
    state
}

/// The pile's card count, its cards in order from the top, and the names on the maybeboard.
fn standing(state: &State) -> (usize, Vec<String>, Vec<String>) {
    let name = |c: &Card| c.scryfall_data.name.clone();
    let deck = state.deck.as_ref().unwrap();
    let mut maybes: Vec<String> = deck.maybeboard.iter().map(|e| name(&e.card)).collect();
    maybes.sort();
    (
        usize::try_from(deck.card_count()).unwrap(),
        state.maybeboard.cards().iter().map(name).collect(),
        maybes,
    )
}

#[test]
fn a_refused_promote_puts_the_card_and_the_count_back_as_a_refused_add_does() {
    let mut state = dealing_maybes(&deck_with_maybes(&["A", "B", "C"]));
    let before = standing(&state);
    let moved = state.update(Action::Swipe(Direction::Right));
    assert_ne!(standing(&state), before);
    let refused = state.update(Action::Failed {
        ticket: ticket_of(&moved),
    });
    assert_eq!(
        refused,
        [Effect::Quiet(Toast::quick(ToastKind::Error, NOT_ADDED))]
    );
    assert_eq!(standing(&state), before);
    let undo = state.update(Action::Undo);
    assert_eq!(moves(&undo), 0, "nothing moved, so nothing to undo");
    assert_eq!(words(&undo), [NOTHING_TO_UNDO]);
}

#[test]
fn refused_promotes_leave_the_ones_that_land_alone() {
    let mut state = dealing_maybes(&deck_with_maybes(&["A", "B", "C"]));
    let before = standing(&state);
    let out: Vec<Ticket> = (0..3)
        .map(|_| ticket_of(&state.update(Action::Swipe(Direction::Right))))
        .collect();
    let _landed = state.update(Action::Landed { ticket: out[0] });
    for ticket in &out[1..] {
        let _refused = state.update(Action::Failed { ticket: *ticket });
    }
    let (count, mut pile, maybes) = standing(&state);
    pile.sort();
    assert_eq!(count, before.0 + 1, "only the one that landed counts");
    assert_eq!(pile, before.1[1..]);
    assert_eq!(maybes, before.2[1..]);
    let undo = state.update(Action::Undo);
    assert_eq!(moves(&undo), 1, "Undo takes the one that landed: {undo:?}");
}

#[test]
fn a_refused_promote_comes_back_once_over_a_rebuilt_pile() {
    // Off to Search and back while the move is out: the pile is rebuilt and its history is gone.
    let built = deck_with_maybes(&["A", "B"]);
    let mut state = dealing_maybes(&built);
    let before = standing(&state);
    let moved = state.update(Action::Swipe(Direction::Right));
    let _search = state.update(Action::PickSource {
        source: Source::Search,
        remembered: None,
    });
    on_maybe(&mut state);
    let _refused = state.update(Action::Failed {
        ticket: ticket_of(&moved),
    });
    assert_eq!(standing(&state), before);

    // A Refresh while the move is out brings the card back first: it isn't dealt twice.
    let moved = state.update(Action::Swipe(Direction::Right));
    let refresh = state.update(Action::Refresh);
    let _reloaded = state.update(Action::DeckLoaded {
        ticket: ticket_of(&refresh),
        deck: Box::new(built),
    });
    let _filtered = state.update(Action::Filter(state.filter().clone()));
    let _refused = state.update(Action::Failed {
        ticket: ticket_of(&moved),
    });
    assert_eq!(standing(&state), before);
}

/// A commander deck one card short of 100: 98 copies on the main board, the commander, and `maybe` on the maybeboard.
fn nearly_full_deck(maybe: &str) -> Deck {
    let mut built = commander_deck(&["Main", maybe]);
    built.entries[0].deck_card.quantity = Quantity::new(98).unwrap();
    built.entries[1].deck_card.board = Board::Maybeboard;
    built
}

#[test]
fn an_add_that_fills_the_deck_warns_and_its_undo_counts_it_back_out() {
    let (mut state, _) = with_deck(&nearly_full_deck("Maybe"));
    assert_eq!(state.fill().map(|f| f.label()).as_deref(), Some("99/100"));
    let effects = state.update(Action::Filter(state.filter().clone()));
    let _searched = state.update(Action::Searched {
        ticket: ticket_of(&effects),
        page: page(vec![card("A"), card("B")]),
    });
    shown(&mut state);

    let full = Toast::normal(ToastKind::Warning, "Deck is full: 100/100");
    let effects = state.update(Action::Swipe(Direction::Right));
    assert!(
        !toasts(&effects).contains(&full),
        "the warning waits for the add to land: {effects:?}"
    );
    assert_eq!(state.fill().map(|f| f.label()).as_deref(), Some("100/100"));
    let _undone = state.update(Action::Undo);
    assert_eq!(
        state.fill().map(|f| f.label()).as_deref(),
        Some("99/100"),
        "undone while out"
    );
    let Some(Effect::AddCard { card, .. }) = effects.first() else {
        panic!("{effects:?}");
    };
    let landed = state.update(Action::Added {
        ticket: ticket_of(&effects),
        deck_card: Box::new(serving_deck_card(card)),
    });
    assert!(
        !toasts(&landed).contains(&full),
        "an undone add never warns"
    );

    let effects = state.update(Action::Swipe(Direction::Right));
    let Some(Effect::AddCard { card, .. }) = effects.first() else {
        panic!("{effects:?}");
    };
    let landed = state.update(Action::Added {
        ticket: ticket_of(&effects),
        deck_card: Box::new(serving_deck_card(card)),
    });
    assert!(toasts(&landed).contains(&full), "{landed:?}");
    let _maybe = state.update(Action::Swipe(Direction::Up));
    assert_eq!(
        state.fill().map(|f| f.label()).as_deref(),
        Some("100/100"),
        "the maybeboard stays out"
    );
}

#[test]
fn an_add_the_server_refuses_at_the_card_limit_shows_only_its_failure() {
    let (mut state, _) = with_deck(&nearly_full_deck("Maybe"));
    let effects = state.update(Action::Filter(state.filter().clone()));
    let _searched = state.update(Action::Searched {
        ticket: ticket_of(&effects),
        page: page(vec![card("A"), card("B")]),
    });
    shown(&mut state);

    let effects = state.update(Action::Swipe(Direction::Right));
    assert_eq!(toasts(&effects), [], "nothing out loud yet: {effects:?}");
    let failed = state.update(Action::Failed {
        ticket: ticket_of(&effects),
    });
    assert_eq!(
        toasts(&failed),
        [],
        "the client's failure toast is the only one: {failed:?}"
    );
    assert_eq!(
        state.fill().map(|f| f.label()).as_deref(),
        Some("99/100"),
        "the refused add counts back out"
    );
}

#[test]
fn a_promote_that_fills_the_deck_warns_and_its_undo_counts_it_back_out() {
    let (mut state, _) = with_deck(&nearly_full_deck("Maybe"));
    let _picked = state.update(Action::PickSource {
        source: Source::Maybeboard,
        remembered: None,
    });
    let _filtered = state.update(Action::Filter(state.filter().clone()));
    let promoted = state.update(Action::Swipe(Direction::Right));
    assert!(
        !words(&promoted).contains(&"Deck is full: 100/100".to_owned()),
        "the warning waits for the move to land: {promoted:?}"
    );
    assert_eq!(state.fill().map(|f| f.label()).as_deref(), Some("100/100"));
    let landed = state.update(Action::Landed {
        ticket: ticket_of(&promoted),
    });
    assert!(
        words(&landed).contains(&"Deck is full: 100/100".to_owned()),
        "{landed:?}"
    );
    let Some(Effect::RecordUndo { action, .. }) = landed.first() else {
        panic!("{landed:?}");
    };
    let undo = state.update(Action::Undo);
    let effects = state.update(Action::Taken {
        ticket: ticket_of(&undo),
        taken: Some(action.clone()),
    });
    let _back = state.update(Action::Landed {
        ticket: ticket_of(&effects),
    });
    assert_eq!(state.fill().map(|f| f.label()).as_deref(), Some("99/100"));
}

/// A deck one land short of its target of 2 and a budget of $10, whose Maybe holds `copies` of a
/// $20 land.
fn land_short_deck(copies: i32) -> Deck {
    let mut built = commander_deck(&[]);
    let mut maybe = land("Taiga");
    maybe.scryfall_data.prices.usd = Some("20.00".to_owned());
    let mut kept = add::entry(built.deck_profile.id, maybe, Board::Maybeboard);
    kept.deck_card.quantity = Quantity::new(copies).unwrap();
    built.entries = vec![
        add::entry(built.deck_profile.id, land("Forest"), Board::Deck),
        kept,
    ];
    built.deck_profile.land_target = Some(2);
    built.deck_profile.price_target = Some(10.0);
    built
}

/// `state` dealing from Maybe.
fn on_maybe(state: &mut State) {
    let _picked = state.update(Action::PickSource {
        source: Source::Maybeboard,
        remembered: None,
    });
    let _filtered = state.update(Action::Filter(state.filter().clone()));
}

#[test]
fn a_promote_says_the_crossings_a_search_add_says_and_its_undo_takes_them_back() {
    for (target, budget) in [(Some(2), None), (None, Some(10.0)), (Some(2), Some(10.0))] {
        let mut built = land_short_deck(1);
        built.deck_profile.land_target = target;
        built.deck_profile.price_target = budget;
        let maybe = built.entries[1].card.clone();
        let mut searched = built.clone();
        searched.entries.truncate(1);
        let mut search = serving_on(&searched, &[maybe]);
        let said = toasts(&search.update(Action::Swipe(Direction::Right)));
        let crossed = if budget.is_some() {
            "budget"
        } else {
            "Land target reached (2)"
        };
        assert!(said[0].text.contains(crossed), "{said:?}");

        let (mut state, _) = with_deck(&built);
        on_maybe(&mut state);
        for round in 0..2 {
            let moved = state.update(Action::Swipe(Direction::Right));
            assert_eq!(toasts(&moved), said, "round {round}");
            let landed = state.update(Action::Landed {
                ticket: ticket_of(&moved),
            });
            let [Effect::RecordUndo { action, .. }] = landed.as_slice() else {
                panic!("said once, before the move lands: {landed:?}");
            };
            let undo = state.update(Action::Undo);
            let back = state.update(Action::Taken {
                ticket: ticket_of(&undo),
                taken: Some(action.clone()),
            });
            let _undone = state.update(Action::Landed {
                ticket: ticket_of(&back),
            });
            let deck = state.deck.as_ref().unwrap();
            assert_eq!(deck.land_count(), 1, "round {round}");
            assert!(deck.total_price() < 1.0, "round {round}");
        }
    }
}

#[test]
fn a_promote_counts_every_copy_and_its_undo_puts_them_all_back() {
    let (mut state, _) = with_deck(&land_short_deck(3));
    on_maybe(&mut state);
    let _moved = state.update(Action::Swipe(Direction::Right));
    assert_eq!(state.deck.as_ref().unwrap().land_count(), 4);
    let _undo = state.update(Action::Undo);
    let failed = state.waiting.last().map(|(ticket, _)| *ticket).unwrap();
    let _back = state.update(Action::Failed { ticket: failed });
    let deck = state.deck.as_ref().unwrap();
    assert_eq!(deck.land_count(), 1);
    assert_eq!(*deck.maybeboard[0].deck_card.quantity, 3);
    assert_eq!(deck.maybeboard[0].deck_card.board, Board::Maybeboard);
}

#[test]
fn a_promote_of_a_card_the_main_deck_holds_is_not_counted_twice() {
    let mut built = land_short_deck(1);
    let mut held = built.entries[1].clone();
    held.deck_card.board = Board::Deck;
    built.entries.push(held);
    let (mut state, _) = with_deck(&built);
    on_maybe(&mut state);
    let moved = state.update(Action::Swipe(Direction::Right));
    assert_eq!(words(&moved), [MOVED_TO_MAINBOARD]);
    assert_eq!(state.deck.as_ref().unwrap().land_count(), 2);
}

#[test]
fn a_format_with_no_fixed_size_has_no_fill() {
    let mut built = commander_deck(&["Main"]);
    built.deck_profile.format = Some(Format::Modern);
    let (state, _) = with_deck(&built);
    assert_eq!(state.fill(), None);
}

/// The end of the pile points at the filter and refresh buttons as their icons, never at Undo.
#[test]
fn the_end_note_offers_the_filter_and_refresh() {
    let note = Source::Search.end_note();
    let plain: String = note.iter().map(Span::text).collect();
    assert_eq!(
        plain,
        "No cards left. Change the funnel filter or refresh to refresh."
    );
    assert_eq!(note[1], icon_key(KeyIcon::Funnel));
    assert_eq!(note[3], icon_key(KeyIcon::Refresh));
    assert!(!plain.to_lowercase().contains("undo"));
}

#[test]
fn a_swipe_with_no_other_toast_confirms_out_loud() {
    let mut state = serving(&[card("A"), card("B")]);
    let effects = state.update(Action::Swipe(Direction::Left));
    assert!(
        effects.contains(&Effect::Confirm(Toast::quick(ToastKind::Info, SKIPPED))),
        "{effects:?}"
    );
    assert!(!effects.iter().any(|e| matches!(e, Effect::Quiet(_))));
}

#[test]
fn next_and_undo_follow_the_live_pile() {
    let mut state = serving(&[card("A"), card("B"), card("C")]);
    assert_eq!(
        state.next().map(|c| c.scryfall_data.name.as_str()),
        Some("B")
    );
    assert!(!state.can_undo(), "nothing swiped yet");
    let _skipped = state.update(Action::Swipe(Direction::Left));
    assert_eq!(
        state.next().map(|c| c.scryfall_data.name.as_str()),
        Some("C")
    );
    assert!(state.can_undo());
    let _picked = state.update(Action::PickSource {
        source: Source::Maybeboard,
        remembered: None,
    });
    assert!(!state.can_undo(), "the maybeboard has no swipes of its own");
}

#[test]
fn a_new_pile_hides_its_next_card_until_its_top_shows() {
    let (mut state, _) = with_deck(&commander_deck(&[]));
    let ticket = ticket_of(&state.update(Action::Filter(state.filter().clone())));
    let _served = state.update(Action::Searched {
        ticket,
        page: page(vec![card("A"), card("B")]),
    });
    assert_eq!(state.next(), None, "behind the ghost");
    shown(&mut state);
    assert_eq!(
        state.next().map(|c| c.scryfall_data.name.as_str()),
        Some("B")
    );
}

#[test]
fn search_takes_an_up_swipe() {
    let state = serving(&[card("A")]);
    assert!(state.takes_up());
}

#[test]
fn a_filter_applied_on_the_maybeboard_searches_nothing_and_asks_for_nothing() {
    let mut built = commander_deck(&["Maybe A"]);
    built.entries[0].deck_card.board = Board::Maybeboard;
    let (mut state, _) = with_deck(&built);
    let _picked = state.update(Action::PickSource {
        source: Source::Maybeboard,
        remembered: None,
    });
    let effects = state.update(Action::Filter(CardQueryBuilder::default()));
    assert_eq!(effects, NOTHING, "no search, no Try a filter");
    assert_eq!(top(&state).as_deref(), Some("Maybe A"));
}

#[test]
fn a_maybeboard_filter_keeps_a_card_in_another_language() {
    let mut built = commander_deck(&["Maybe A", "Maybe B"]);
    for entry in &mut built.entries {
        entry.deck_card.board = Board::Maybeboard;
    }
    built.entries[1].card.scryfall_data.lang = "ja".to_owned();
    let (mut state, _) = with_deck(&built);
    let _picked = state.update(Action::PickSource {
        source: Source::Maybeboard,
        remembered: None,
    });
    let mut filter = CardQueryBuilder::default();
    filter.set_name_contains("Maybe B");
    let _ = state.update(Action::Filter(filter));
    assert_eq!(top(&state).as_deref(), Some("Maybe B"));
}

#[test]
fn undoing_a_search_maybe_counts_it_off_the_deck_only_once_promoted() {
    for promoted in [false, true] {
        let mut built = commander_deck(&["Main"]);
        built.entries[0].deck_card.quantity = Quantity::new(98).unwrap();
        let maybe = card("Maybe");
        let mut state = serving_on(&built, &[maybe.clone(), card("Next")]);
        let effects = state.update(Action::Swipe(Direction::Up));
        let recorded = state.update(Action::Added {
            ticket: ticket_of(&effects),
            deck_card: Box::new(serving_deck_card(&maybe)),
        });
        let [Effect::RecordUndo { action: added, .. }] = recorded.as_slice() else {
            panic!("{recorded:?}");
        };
        if promoted {
            for source in [Source::Maybeboard, Source::Search] {
                let _picked = state.update(Action::PickSource {
                    source,
                    remembered: None,
                });
                if source == Source::Maybeboard {
                    let _filtered = state.update(Action::Filter(state.filter().clone()));
                    let moved = state.update(Action::Swipe(Direction::Right));
                    let _landed = state.update(Action::Landed {
                        ticket: ticket_of(&moved),
                    });
                }
            }
        }
        let undo = state.update(Action::Undo);
        let deleting = state.update(Action::Taken {
            ticket: ticket_of(&undo),
            taken: Some(added.clone()),
        });
        let effects = state.update(Action::Landed {
            ticket: ticket_of(&deleting),
        });
        assert_eq!(words(&effects), [UNDID_MAYBEBOARD], "promoted {promoted}");
        assert_eq!(
            state.fill().map(|f| f.label()).as_deref(),
            Some("99/100"),
            "promoted {promoted}"
        );
    }
}

#[test]
fn a_resumed_stack_forgets_adds_the_deck_no_longer_holds() {
    for held in [false, true] {
        let added = card("Added");
        let mut state = serving(&[added.clone(), card("Skipped"), card("Next")]);
        let effects = state.update(Action::Swipe(Direction::Right));
        let _recorded = state.update(Action::Added {
            ticket: ticket_of(&effects),
            deck_card: Box::new(serving_deck_card(&added)),
        });
        let _skipped = state.update(Action::Swipe(Direction::Left));
        let mut deck_now = commander_deck(&[]);
        if held {
            deck_now.entries = deck(deck_now.deck_profile.clone(), vec![added]).entries;
        }
        let mut back = State::new();
        let effects = back.update(Action::Load {
            deck_id: deck_now.deck_profile.id,
            filter: Some(state.filter().clone()),
            parked: state.parked().map(Box::new),
        });
        let _loaded = back.update(Action::DeckLoaded {
            ticket: ticket_of(&effects),
            deck: Box::new(deck_now),
        });
        assert_eq!(
            words(&back.update(Action::Undo)),
            [UNDID_SKIP],
            "held {held}"
        );
        let effects = back.update(Action::Undo);
        let claims_the_add = effects.iter().any(|e| {
            matches!(
                e,
                Effect::TakeUndo {
                    claim: UndoClaim::Added { .. },
                    ..
                }
            )
        });
        assert_eq!(claims_the_add, held, "held {held}: {effects:?}");
        if !held {
            assert_eq!(words(&effects), [NOTHING_TO_UNDO]);
        }
    }
}

/// Off to Search and back to Maybe.
fn trip(state: &mut State) {
    let _search = state.update(Action::PickSource {
        source: Source::Search,
        remembered: None,
    });
    on_maybe(state);
}

#[test]
fn undo_reaches_a_promote_across_a_trip_to_search() {
    let mut state = dealing_maybes(&deck_with_maybes(&["A", "B", "C"]));
    let before = standing(&state);
    let _skipped = state.update(Action::Swipe(Direction::Left));
    let moved = state.update(Action::Swipe(Direction::Right));
    let _landed = state.update(Action::Landed {
        ticket: ticket_of(&moved),
    });
    trip(&mut state);
    assert_eq!(top(&state).as_deref(), Some("C"), "the pile where it was");
    assert!(state.can_undo());

    let undo = state.update(Action::Undo);
    let moving = state.update(Action::Taken {
        ticket: ticket_of(&undo),
        taken: None,
    });
    assert_eq!(moves(&moving), 1, "{moving:?}");
    let _back = state.update(Action::Landed {
        ticket: ticket_of(&moving),
    });
    assert_eq!(top(&state).as_deref(), Some("B"));
    trip(&mut state);
    let _undone = state.update(Action::Undo);
    assert_eq!(top(&state).as_deref(), Some("A"), "the skip under it");
    assert_eq!(standing(&state), before);
    assert!(!state.can_undo());
}

#[test]
fn a_new_maybe_filter_still_deals_from_the_first_card() {
    let mut state = dealing_maybes(&deck_with_maybes(&["A", "B"]));
    let _skipped = state.update(Action::Swipe(Direction::Left));
    let _search = state.update(Action::PickSource {
        source: Source::Search,
        remembered: None,
    });
    let mut named = CardQueryBuilder::default();
    named.set_sort(CardSortKey::Name);
    let _maybe = state.update(Action::PickSource {
        source: Source::Maybeboard,
        remembered: Some(named),
    });
    let _filtered = state.update(Action::Filter(state.filter().clone()));
    assert_eq!(top(&state).as_deref(), Some("A"));
}

#[test]
fn a_card_taken_off_the_deck_from_search_leaves_maybe_nothing_to_undo() {
    let maybe = card("Maybe");
    let mut state = serving_on(&commander_deck(&["Main"]), &[maybe.clone(), card("Next")]);
    let sent = state.update(Action::Swipe(Direction::Up));
    let _added = state.update(Action::Added {
        ticket: ticket_of(&sent),
        deck_card: Box::new(serving_deck_card(&maybe)),
    });
    on_maybe(&mut state);
    let moved = state.update(Action::Swipe(Direction::Right));
    let _landed = state.update(Action::Landed {
        ticket: ticket_of(&moved),
    });
    let _search = state.update(Action::PickSource {
        source: Source::Search,
        remembered: None,
    });
    let undo = state.update(Action::Undo);
    let deleting = state.update(Action::Taken {
        ticket: ticket_of(&undo),
        taken: None,
    });
    let _deleted = state.update(Action::Landed {
        ticket: ticket_of(&deleting),
    });
    on_maybe(&mut state);
    assert!(!state.can_undo());
}

/// Add opened with `filter`, its deck's first fetch refused. Returns the search's ticket too, when one is out.
fn deck_refused(filter: Option<CardQueryBuilder>) -> (State, Option<Ticket>) {
    let mut state = State::new();
    let effects = state.update(Action::Load {
        deck_id: Uuid::new_v4(),
        filter,
        parked: None,
    });
    let search = effects.iter().find_map(|e| {
        if let Effect::Search { ticket, .. } = e {
            Some(*ticket)
        } else {
            None
        }
    });
    assert!(state.deck_loading());
    let ticket = effects
        .iter()
        .find_map(|e| {
            if let Effect::FetchDeck { ticket, .. } = e {
                Some(*ticket)
            } else {
                None
            }
        })
        .unwrap();
    assert_eq!(state.update(Action::Failed { ticket }), NOTHING);
    (state, search)
}

#[test]
fn a_failed_deck_leaves_the_search_pile_on_show() {
    let mut filter = CardQueryBuilder::new();
    filter.set_name_contains("bear");
    let (mut state, search) = deck_refused(Some(filter));
    assert_eq!(state.load_failure(), None, "the search is still out");
    let _ = state.update(Action::Searched {
        ticket: search.unwrap(),
        page: page(vec![card("Bear"), card("Cub")]),
    });
    shown(&mut state);
    assert_eq!(state.pile(), Pile::Cards);
    assert_eq!(state.load_failure(), None);
    assert!(state.deck_failed() && !state.deck_loading());

    let ticket = ticket_of(&state.update(Action::Retry));
    assert!(!state.deck_failed() && state.deck_loading());
    let effects = state.update(Action::DeckLoaded {
        ticket,
        deck: Box::new(commander_deck(&[])),
    });
    assert!(!effects.contains(&Effect::Rerun), "{effects:?}");
    assert_eq!(top(&state).as_deref(), Some("Bear"), "the pile holds still");
    assert!(state.drawer().is_some());
}

#[test]
fn a_failed_deck_goes_unsaid_only_under_cards() {
    let named = || {
        let mut filter = CardQueryBuilder::new();
        filter.set_name_contains("bear");
        Some(filter)
    };
    let (mut state, search) = deck_refused(named());
    assert_eq!(state.deck_failure(false), DeckFailure::Waiting);
    assert_eq!(state.deck_failure(true), DeckFailure::OnScreen);
    let _ = state.update(Action::Searched {
        ticket: search.unwrap(),
        page: page(vec![card("Bear")]),
    });
    assert_eq!(state.deck_failure(false), DeckFailure::Unsaid);
    assert_eq!(state.deck_failure(true), DeckFailure::OnScreen);
    let _ = state.update(Action::Retry);
    assert_eq!(state.deck_failure(false), DeckFailure::Settled);

    let (mut state, search) = deck_refused(named());
    let _ = state.update(Action::Failed {
        ticket: search.unwrap(),
    });
    assert_eq!(state.deck_failure(false), DeckFailure::OnScreen);

    let (state, _) = deck_refused(None);
    assert_eq!(state.deck_failure(false), DeckFailure::OnScreen);
}

#[test]
fn maybe_offers_retry_when_the_deck_failed_and_deals_once_it_loads() {
    let (mut state, _) = deck_refused(None);
    assert_eq!(state.load_failure(), Some(deck_cards::LOAD_FAILED));
    let _ = state.update(Action::PickSource {
        source: Source::Maybeboard,
        remembered: None,
    });
    let _ = state.update(Action::Filter(state.filter().clone()));
    assert_eq!(state.load_failure(), Some(deck_cards::LOAD_FAILED));

    let ticket = ticket_of(&state.update(Action::Retry));
    assert_eq!(state.load_failure(), None, "the ghost while it runs");
    let mut built = commander_deck(&["Maybe"]);
    built.entries[0].deck_card.board = Board::Maybeboard;
    let effects = state.update(Action::DeckLoaded {
        ticket,
        deck: Box::new(built),
    });
    assert!(effects.contains(&Effect::Rerun), "{effects:?}");
    assert!(state.filter().is_empty(), "Maybe's filter stays its own");
    let _ = state.update(Action::Filter(state.filter().clone()));
    assert_eq!(state.pile(), Pile::Cards);

    let _ = state.update(Action::PickSource {
        source: Source::Search,
        remembered: Some(CardQueryBuilder::new()),
    });
    assert!(
        state.context().serves(state.filter()),
        "Search takes the deck's context on the way back"
    );
}

/// A deck on `format` with no commander and `lands` for its land target.
fn sixty(format: Format, lands: Option<i32>) -> Deck {
    let mut built = pile_deck();
    built.deck_profile.format = Some(format);
    built.deck_profile.land_target = lands;
    built
}

/// Leaves `state` as a client does and opens Add again on `built`, the pile parked: the new state and the effects of the deck landing.
fn come_back(state: &State, built: &Deck) -> (State, Vec<Effect>) {
    let mut back = State::remembering(state.seeded().cloned());
    let effects = back.update(Action::Load {
        deck_id: built.deck_profile.id,
        filter: Some(state.filter().clone()),
        parked: state.parked().map(Box::new),
    });
    let ticket = ticket_of(&effects);
    let effects = back.update(Action::DeckLoaded {
        ticket,
        deck: Box::new(built.clone()),
    });
    (back, effects)
}

#[test]
fn coming_back_to_a_changed_deck_searches_with_the_deck_as_it_is_now() {
    let mut built = sixty(Format::Modern, Some(0));
    let (mut state, _) = with_deck(&built);
    let mut named = state.filter().clone();
    named.set_name_contains("elf");
    let ticket = ticket_of(&state.update(Action::Filter(named)));
    let _ = state.update(Action::Searched {
        ticket,
        page: page(vec![card("Elf"), card("Elves")]),
    });
    shown(&mut state);

    let (same, effects) = come_back(&state, &built);
    assert_eq!(same.filter(), state.filter());
    assert!(!effects.contains(&Effect::Rerun), "the pile resumes");

    built.deck_profile.format = Some(Format::Standard);
    built.deck_profile.land_target = Some(25);
    let (back, effects) = come_back(&state, &built);
    let filter = back.filter();
    assert_eq!(
        filter.legalities_contains_any(),
        Some(&["standard".to_owned()][..])
    );
    assert_eq!(filter.card_type_excludes_any(), None);
    assert_eq!(filter.name_contains(), Some("elf"), "the user's own part");
    assert!(effects.contains(&Effect::Rerun), "the old pile goes");
}

/// Search on a Modern deck with an add and then a skip behind the cursor, and the deck now.
fn added_then_skipped() -> (State, Deck) {
    let mut built = sixty(Format::Modern, None);
    let (mut state, _) = with_deck(&built);
    let mut named = state.filter().clone();
    named.set_name_contains("elf");
    let ticket = ticket_of(&state.update(Action::Filter(named)));
    let added = card("Added");
    let _ = state.update(Action::Searched {
        ticket,
        page: page(vec![added.clone(), card("Skipped"), card("Next")]),
    });
    shown(&mut state);
    let effects = state.update(Action::Swipe(Direction::Right));
    let _ = state.update(Action::Added {
        ticket: ticket_of(&effects),
        deck_card: Box::new(serving_deck_card(&added)),
    });
    let _ = state.update(Action::Swipe(Direction::Left));
    built.entries = deck(built.deck_profile.clone(), vec![added]).entries;
    (state, built)
}

#[test]
fn a_changed_deck_leaves_the_old_pile_s_adds_to_undo_and_not_its_skips() {
    let (state, mut built) = added_then_skipped();
    let (mut same, _) = come_back(&state, &built);
    assert_eq!(words(&same.update(Action::Undo)), [UNDID_SKIP]);

    built.deck_profile.format = Some(Format::Standard);
    let (mut back, _) = come_back(&state, &built);
    let effects = back.update(Action::Undo);
    assert!(
        effects.iter().any(|e| matches!(
            e,
            Effect::TakeUndo {
                claim: UndoClaim::Added { .. },
                ..
            }
        )),
        "the add is still in the deck: {effects:?}"
    );
    assert_eq!(top(&back).as_deref(), Some("Added"));
    assert!(!back.can_undo());
}

#[test]
fn a_changed_deck_that_lands_under_maybe_drops_the_old_skips_on_the_way_back_to_search() {
    let (state, mut built) = added_then_skipped();
    built.deck_profile.format = Some(Format::Standard);
    let mut back = State::remembering(state.seeded().cloned());
    let effects = back.update(Action::Load {
        deck_id: built.deck_profile.id,
        filter: Some(state.filter().clone()),
        parked: state.parked().map(Box::new),
    });
    let ticket = ticket_of(&effects);
    on_maybe(&mut back);
    let _ = back.update(Action::DeckLoaded {
        ticket,
        deck: Box::new(built),
    });
    let _ = back.update(Action::PickSource {
        source: Source::Search,
        remembered: Some(state.filter().clone()),
    });
    let _ = back.update(Action::Undo);
    assert_eq!(top(&back).as_deref(), Some("Added"));
}

#[test]
fn a_remembered_filter_that_asked_waits_for_the_deck_instead_of_searching() {
    let built = sixty(Format::Modern, Some(0));
    let (state, _) = with_deck(&built);
    let mut back = State::remembering(state.seeded().cloned());
    let effects = back.update(Action::Load {
        deck_id: built.deck_profile.id,
        filter: Some(state.filter().clone()),
        parked: None,
    });
    assert!(!has_search(&effects), "{effects:?}");
    let ticket = ticket_of(&effects);
    let effects = back.update(Action::DeckLoaded {
        ticket,
        deck: Box::new(built),
    });
    assert!(effects.contains(&Effect::Rerun));
    let _ = back.update(Action::Filter(back.filter().clone()));
    assert_eq!(back.ghost_note(), Some(TRY_A_FILTER));
}

#[test]
fn the_deck_button_is_a_chart_only_on_a_deck_with_no_fixed_size() {
    assert_eq!(
        State::new().deck_button(),
        DeckButton::Count,
        "still loading"
    );
    for (built, button) in [
        (commander_deck(&[]), DeckButton::Count),
        (sixty(Format::Modern, None), DeckButton::Chart),
        (pile_deck(), DeckButton::Chart),
    ] {
        assert_eq!(with_deck(&built).0.deck_button(), button);
    }
}

#[test]
fn the_hint_explains_synergy_only_on_a_deck_with_a_commander() {
    assert_eq!(
        State::new().synergy_button(),
        SynergyButton::Shown,
        "still loading, with the button's place held"
    );
    for (built, button) in [
        (commander_deck(&[]), SynergyButton::Shown),
        (sixty(Format::Modern, None), SynergyButton::Absent),
        (pile_deck(), SynergyButton::Absent),
    ] {
        assert_eq!(with_deck(&built).0.synergy_button(), button);
    }
}

/// Whether the x shows, and whether the drawer's Reset is off.
fn x_and_reset_off(state: &State) -> (bool, bool) {
    let filter = state.filter();
    let rule = ResetRule::AddSearch(state.filter_context(filter));
    (
        state.filter_on(filter),
        draft::cleared(&rule, filter).is_none(),
    )
}

/// The land target moves under a filter Add filled in, both ways, with no change to the filter.
#[test]
fn crossing_the_land_target_is_no_filter_of_the_user_s() {
    let (mut state, _) = with_deck(&sixty(Format::Modern, Some(1)));
    let _ = state.deck.as_mut().unwrap().count_in(land("Forest"));
    assert!(state.context().lands_at_target);
    assert_eq!(x_and_reset_off(&state), (false, true), "reached");

    let mut full = sixty(Format::Modern, Some(1));
    full.entries = deck(full.deck_profile.clone(), vec![land("Forest")]).entries;
    let (mut state, _) = with_deck(&full);
    assert!(excludes_lands(state.filter()));
    let _ = state
        .deck
        .as_mut()
        .unwrap()
        .count_out(&full.entries[0].card);
    assert!(!state.context().lands_at_target);
    assert_eq!(x_and_reset_off(&state), (false, true), "undone");
}

#[test]
fn the_land_exclude_taken_off_keeps_the_x_until_reset_gives_it_back() {
    let built = sixty(Format::Modern, Some(0));
    let (mut state, _) = with_deck(&built);
    let fresh = state.filter().clone();
    let mut with_lands = fresh.clone();
    with_lands.unset_card_type_excludes_any();
    let _ = state.update(Action::Filter(with_lands));
    assert_eq!(x_and_reset_off(&state), (true, false));
    let (mut back, _) = come_back(&state, &built);
    assert_eq!(x_and_reset_off(&back), (true, false), "left and back");
    let rule = ResetRule::AddSearch(back.filter_context(back.filter()));
    let reset = draft::cleared(&rule, back.filter()).unwrap();
    let _ = back.update(Action::Filter(reset));
    assert_eq!(back.filter(), &fresh);
    assert_eq!(x_and_reset_off(&back), (false, true));
}

#[test]
fn exact_colors_stay_alone_across_a_return_even_when_saved_beside_the_deck_s() {
    let built = commander_deck(&[]);
    let (mut state, _) = with_deck(&built);
    let own = state.context().colors.unwrap();
    let mut exact = state.filter().clone();
    exact.unset_color_identity_within();
    exact.set_color_identity_equals(vec![Color::White].into());
    let mut saved_with_both = exact.clone();
    saved_with_both.set_color_identity_within(own);
    for saved in [exact.clone(), saved_with_both] {
        let _ = state.update(Action::Filter(saved));
        let (back, _) = come_back(&state, &built);
        assert_eq!(back.filter(), &exact);
        assert!(back.filter_on(back.filter()));
    }
}

/// The user's clear outlasts leaving Add, twice, and ends with Reset or with a changed deck.
#[test]
fn a_cleared_legality_or_color_stays_cleared_until_reset_or_a_changed_deck() {
    let built = commander_deck(&[]);
    let (mut state, _) = with_deck(&built);
    let fresh = state.filter().clone();
    let mut any_format = fresh.clone();
    any_format.unset_legalities_contains_any();
    let mut any_colors = fresh.clone();
    any_colors.unset_color_identity_within();
    for cleared in [any_format, any_colors] {
        let _ = state.update(Action::Filter(cleared.clone()));
        let (back, _) = come_back(&state, &built);
        let (mut back, _) = come_back(&back, &built);
        assert_eq!(back.filter(), &cleared);
        assert_eq!(x_and_reset_off(&back), (true, false));

        let mut brawl = built.clone();
        brawl.deck_profile.format = Some(Format::Brawl);
        let (moved, _) = come_back(&back, &brawl);
        assert_eq!(
            moved.filter().legalities_contains_any(),
            Some(&["brawl".to_owned()][..])
        );
        assert_eq!(
            moved.filter().color_identity_within(),
            cleared.color_identity_within(),
            "the colors didn't change"
        );

        let rule = ResetRule::AddSearch(back.filter_context(back.filter()));
        let reset = draft::cleared(&rule, back.filter()).unwrap();
        let _ = back.update(Action::Filter(reset));
        assert_eq!(back.filter(), &fresh);
    }
}

#[test]
fn a_new_commander_brings_its_colors_to_a_filter_whose_colors_were_cleared() {
    let was = AddDeck::from_deck(&commander_deck(&[]));
    let mut now = was.clone();
    now.colors = Some(vec![Color::Red].into());
    let mut filter = was.context().fresh_search();
    filter.unset_color_identity_within();
    let _ = now.reseed(&mut filter, &Seeded::first(was.context()));
    assert_eq!(filter.color_identity_within(), now.colors.as_ref());
}

/// Under the target nothing but the user puts a Land exclude in, even one who took Add's off before.
#[test]
fn a_land_exclude_picked_under_the_target_is_the_user_s() {
    let (mut state, _) = with_deck(&sixty(Format::Modern, Some(1)));
    let mut no_lands = state.filter().clone();
    no_lands.set_card_type_excludes_any(vec![CardType::Land]);
    let _ = state.update(Action::Filter(no_lands));
    assert_eq!(x_and_reset_off(&state), (true, false));
}

#[test]
fn a_pile_parked_at_its_end_asks_for_more() {
    let mut state = serving(&[card("A")]);
    let _skipped = state.update(Action::Swipe(Direction::Left));
    let load = |parked: ParkedStack| Action::Load {
        deck_id: state.deck_id().unwrap(),
        filter: Some(state.filter().clone()),
        parked: Some(Box::new(parked)),
    };
    let asks = |effects: &[Effect]| effects.iter().any(|e| matches!(e, Effect::LoadMore { .. }));
    let mut parked = state.parked().unwrap();
    parked.exhausted = false;
    let mut back = State::new();
    assert!(asks(&back.update(load(parked.clone()))));
    assert_eq!(back.pile(), Pile::Loading);
    parked.exhausted = true;
    let mut spent = State::new();
    assert!(!asks(&spent.update(load(parked))));
    assert_eq!(spent.pile(), Pile::End);
}

/// Add left and opened again, with the writes it left still out: the ticket numbers go on, and
/// the pile is the one parked.
fn reopen(state: &mut State) -> Vec<Effect> {
    let deck_id = state.deck_id().unwrap();
    let parked = state.parked().map(Box::new);
    let filter = parked.as_ref().map(|p| p.filter.clone());
    state.come_back();
    state.update(Action::Load {
        deck_id,
        filter,
        parked,
    })
}

/// The ticket of the write among `effects`.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "a test: every other effect carries no write"
)]
fn write_of(effects: &[Effect]) -> Ticket {
    effects
        .iter()
        .find_map(|effect| match effect {
            Effect::AddCard { ticket, .. }
            | Effect::SkipCard { ticket, .. }
            | Effect::PromoteCard { ticket, .. }
            | Effect::UndoAdd { ticket, .. }
            | Effect::UndoPromote { ticket, .. } => Some(*ticket),
            _ => None,
        })
        .expect("a write")
}

fn two_dealt() -> State {
    serving(&[land("First"), land("Second")])
}

#[test]
fn an_add_refused_after_leaving_puts_its_card_back_on_the_pile_back_finds() {
    let mut state = two_dealt();
    let ticket = write_of(&state.update(Action::Swipe(Direction::Right)));
    let _effects = reopen(&mut state);
    assert_eq!(top(&state).as_deref(), Some("Second"));
    assert!(state.card_out(ticket).is_some(), "it is still out");
    let _effects = state.update(Action::Failed { ticket });
    assert_eq!(top(&state).as_deref(), Some("First"));
    assert!(!state.can_undo(), "nothing was added");
}

#[test]
fn an_add_refused_while_away_is_on_top_in_the_parked_pile() {
    let mut state = two_dealt();
    let ticket = write_of(&state.update(Action::Swipe(Direction::Right)));
    let _effects = state.update(Action::Failed { ticket });
    let _effects = reopen(&mut state);
    assert_eq!(top(&state).as_deref(), Some("First"));
}

#[test]
fn an_add_undone_after_coming_back_is_deleted_once_it_lands() {
    let mut state = two_dealt();
    let effects = state.update(Action::Swipe(Direction::Right));
    let ticket = write_of(&effects);
    let card = state.card_out(ticket).unwrap().clone();
    let _effects = reopen(&mut state);
    let undone = state.update(Action::Undo);
    assert!(!undone.iter().any(|e| matches!(e, Effect::TakeUndo { .. })));
    let row =
        write_repeat::landed_deck_card(state.deck_id().unwrap(), &add_request(&card, Board::Deck))
            .unwrap();
    let landed = state.update(Action::Added {
        ticket,
        deck_card: Box::new(row),
    });
    assert!(
        matches!(landed.as_slice(), [e @ Effect::DeleteUndoneAdd { .. }] if e.outlives_screen())
    );
}

#[test]
fn an_add_undone_while_out_is_listed_for_a_closing_page_until_it_lands() {
    let mut state = two_dealt();
    let ticket = write_of(&state.update(Action::Swipe(Direction::Right)));
    let card_id = state.card_out(ticket).unwrap().scryfall_data.id;
    assert!(state.undone_adds_out().is_empty(), "the add stands");
    let _effects = state.update(Action::Undo);
    assert_eq!(state.undone_adds_out(), [card_id]);
    let _effects = state.update(Action::Failed { ticket });
    assert!(state.undone_adds_out().is_empty(), "nothing is out");
}

#[test]
fn an_add_still_out_stays_on_the_pile_when_the_deck_loads_without_it() {
    let mut state = two_dealt();
    let ticket = write_of(&state.update(Action::Swipe(Direction::Right)));
    let effects = reopen(&mut state);
    let _effects = state.update(Action::DeckLoaded {
        ticket: ticket_of(&effects),
        deck: Box::new(pile_deck()),
    });
    assert!(state.can_undo(), "the add is still the last swipe");
    let _effects = state.update(Action::Failed { ticket });
    assert_eq!(top(&state).as_deref(), Some("First"));
}

#[test]
fn a_skip_refused_after_leaving_puts_its_card_back_on_the_pile_back_finds() {
    let mut state = two_dealt();
    let ticket = write_of(&state.update(Action::Swipe(Direction::Left)));
    let _effects = reopen(&mut state);
    let _effects = state.update(Action::Failed { ticket });
    assert_eq!(top(&state).as_deref(), Some("First"));
}

#[test]
fn an_undo_that_never_went_out_steps_forward_on_the_pile_back_finds() {
    let mut state = two_dealt();
    let ticket = write_of(&state.update(Action::Swipe(Direction::Right)));
    let card = state.card_out(ticket).unwrap().clone();
    let deck_id = state.deck_id().unwrap();
    let row = write_repeat::landed_deck_card(deck_id, &add_request(&card, Board::Deck)).unwrap();
    let _effects = state.update(Action::Added {
        ticket,
        deck_card: Box::new(row),
    });
    let taking = state.update(Action::Undo);
    let Some(Effect::TakeUndo { ticket: claim, .. }) =
        taking.iter().find(|e| matches!(e, Effect::TakeUndo { .. }))
    else {
        panic!("the add's undo asks for its entry: {taking:?}");
    };
    let entry = UndoAction::Added {
        card_id: card.scryfall_data.id,
        card_name: card.scryfall_data.name,
    };
    let ticket = write_of(&state.update(Action::Taken {
        ticket: *claim,
        taken: Some(entry),
    }));
    let _effects = reopen(&mut state);
    let back = state.update(Action::NotSent { ticket });
    assert!(back.iter().any(|e| matches!(e, Effect::RecordUndo { .. })));
    assert_eq!(top(&state).as_deref(), Some("Second"));
    assert!(state.can_undo(), "the add stands");
}

/// A move off Maybe, left while it is out, and the ticket it holds.
fn moved_and_left() -> (State, Ticket) {
    let mut state = maybeboard_of_one();
    let ticket = write_of(&state.update(Action::Swipe(Direction::Right)));
    let _effects = reopen(&mut state);
    (state, ticket)
}

#[test]
fn a_move_from_maybe_that_lands_after_leaving_can_be_undone() {
    let (mut state, ticket) = moved_and_left();
    let landed = state.update(Action::Landed { ticket });
    assert!(landed.iter().any(|e| {
        matches!(
            e,
            Effect::RecordUndo {
                action: UndoAction::MovedBoard { .. },
                ..
            }
        ) && e.outlives_screen()
    }));
}

#[test]
fn a_move_from_maybe_refused_after_leaving_records_no_undo() {
    let (mut state, ticket) = moved_and_left();
    let failed = state.update(Action::Failed { ticket });
    assert!(
        !failed
            .iter()
            .any(|e| matches!(e, Effect::RecordUndo { .. }))
    );
}

#[test]
fn a_resumed_pile_drops_a_card_the_deck_took_in_meanwhile() {
    let mut built = commander_deck(&[]);
    let quick_added = card("B");
    let mut state = serving_on(&built, &[card("A"), quick_added.clone(), card("C")]);
    let _skipped = state.update(Action::Swipe(Direction::Left));
    built.entries = deck(built.deck_profile.clone(), vec![quick_added]).entries;
    let (back, _) = come_back(&state, &built);
    assert_eq!(top(&back).as_deref(), Some("C"));
}

#[test]
fn a_resumed_pile_the_deck_emptied_searches_again() {
    let mut built = commander_deck(&[]);
    let quick_added = card("B");
    let mut state = serving_on(&built, &[card("A"), quick_added.clone()]);
    let _skipped = state.update(Action::Swipe(Direction::Left));
    built.entries = deck(built.deck_profile.clone(), vec![quick_added]).entries;
    let (back, effects) = come_back(&state, &built);
    assert_eq!(top(&back), None);
    assert!(effects.contains(&Effect::Rerun), "{effects:?}");
}

#[test]
fn a_card_whose_undo_is_still_out_stays_when_the_deck_loads() {
    let mut built = commander_deck(&[]);
    let undone = card("A");
    let parked = serving_on(&built, &[undone.clone(), card("B")]);
    let mut state = State::remembering(parked.seeded().cloned());
    let loading = ticket_of(&state.update(Action::Load {
        deck_id: built.deck_profile.id,
        filter: Some(parked.filter().clone()),
        parked: parked.parked().map(Box::new),
    }));
    let add = ticket_of(&state.update(Action::Swipe(Direction::Right)));
    let _landed = state.update(Action::Added {
        ticket: add,
        deck_card: Box::new(serving_deck_card(&undone)),
    });
    let claim = ticket_of(&state.update(Action::Undo));
    let deleting = state.update(Action::Taken {
        ticket: claim,
        taken: Some(UndoAction::Added {
            card_id: undone.scryfall_data.id,
            card_name: "A".to_owned(),
        }),
    });
    assert!(matches!(deleting.as_slice(), [Effect::UndoAdd { .. }]));
    built.entries = deck(built.deck_profile.clone(), vec![undone]).entries;
    let _loaded = state.update(Action::DeckLoaded {
        ticket: loading,
        deck: Box::new(built),
    });
    assert_eq!(top(&state).as_deref(), Some("A"));
}

#[test]
fn a_card_the_deck_already_holds_leaves_the_pile() {
    let mut state = serving(&[card("A"), card("B")]);
    let effects = state.update(Action::Swipe(Direction::Right));
    let refused = state.update(Action::AlreadyIn {
        ticket: ticket_of(&effects),
    });
    assert_eq!(
        refused,
        [Effect::Quiet(Toast::quick(ToastKind::Error, NOT_ADDED))],
        "the chip says what it says of any refused add"
    );
    assert_eq!(top(&state).as_deref(), Some("B"));
    assert!(!state.can_undo(), "nothing of this visit's to undo");
}

#[test]
fn a_card_the_deck_already_holds_leaves_the_pile_after_its_undo() {
    let mut state = serving(&[card("A"), card("B")]);
    let add = ticket_of(&state.update(Action::Swipe(Direction::Right)));
    let _undone = state.update(Action::Undo);
    assert_eq!(top(&state).as_deref(), Some("A"));
    let refused = state.update(Action::AlreadyIn { ticket: add });
    assert_eq!(refused, NOTHING);
    assert_eq!(top(&state).as_deref(), Some("B"));
}

#[test]
fn a_pile_whose_only_card_the_deck_already_holds_searches_again() {
    let mut state = serving(&[card("A")]);
    let add = ticket_of(&state.update(Action::Swipe(Direction::Right)));
    let refused = state.update(Action::AlreadyIn { ticket: add });
    assert_eq!(top(&state), None);
    assert!(refused.contains(&Effect::Rerun), "{refused:?}");
}

#[test]
fn an_add_again_after_a_refused_undo_counts_the_card_once() {
    let added = card("A");
    let mut state = serving(&[added.clone(), card("B")]);
    let add = ticket_of(&state.update(Action::Swipe(Direction::Right)));
    let _landed = state.update(Action::Added {
        ticket: add,
        deck_card: Box::new(serving_deck_card(&added)),
    });
    let with_it = state.fill();
    let claim = ticket_of(&state.update(Action::Undo));
    let delete = ticket_of(&state.update(Action::Taken {
        ticket: claim,
        taken: None,
    }));
    let again = ticket_of(&state.update(Action::Swipe(Direction::Right)));
    let _refused = state.update(Action::Failed { ticket: delete });
    assert_eq!(state.fill(), with_it, "the deck still holds it");
    let _held = state.update(Action::AlreadyIn { ticket: again });
    assert_eq!(state.fill(), with_it, "one copy, counted once");
}

#[test]
fn a_card_another_tab_added_counts_though_its_add_was_undone() {
    let mut state = serving(&[card("A"), card("B")]);
    let without = state.fill();
    let add = ticket_of(&state.update(Action::Swipe(Direction::Right)));
    let with_it = state.fill();
    let _undone = state.update(Action::Undo);
    assert_eq!(state.fill(), without);
    let _held = state.update(Action::AlreadyIn { ticket: add });
    assert_eq!(state.fill(), with_it, "the other tab's copy is in the deck");
}

/// A state that added its top card, undid it and added it again, all before the first add
/// answered, then heard that the first landed. Returns the newer add's ticket.
fn added_again_before_the_answer() -> (State, Ticket) {
    let added = card("A");
    let mut state = serving(&[added.clone(), card("B")]);
    let first = ticket_of(&state.update(Action::Swipe(Direction::Right)));
    let _undone = state.update(Action::Undo);
    let again = ticket_of(&state.update(Action::Swipe(Direction::Right)));
    let landed = state.update(Action::Added {
        ticket: first,
        deck_card: Box::new(serving_deck_card(&added)),
    });
    assert!(
        matches!(landed.as_slice(), [Effect::DeleteUndoneAdd { .. }]),
        "{landed:?}"
    );
    (state, again)
}

#[test]
fn an_add_again_that_beats_its_own_delete_comes_back_on_top() {
    let without = serving(&[card("A"), card("B")]).fill();
    let (mut state, again) = added_again_before_the_answer();
    let _refused = state.update(Action::AlreadyIn { ticket: again });
    assert_eq!(top(&state).as_deref(), Some("A"), "the delete takes it off");
    assert_eq!(state.fill(), without);
}

#[test]
fn an_add_undone_twice_before_the_answer_is_not_counted() {
    let without = serving(&[card("A"), card("B")]).fill();
    let (mut state, again) = added_again_before_the_answer();
    let _undone = state.update(Action::Undo);
    let _refused = state.update(Action::AlreadyIn { ticket: again });
    assert_eq!(top(&state).as_deref(), Some("A"));
    assert_eq!(state.fill(), without);
}

/// The names `state` would deal from the top, read by passing each card.
fn names_ahead(state: &State) -> Vec<String> {
    let mut walked = state.clone();
    let mut names = Vec::new();
    while let Some(name) = top(&walked) {
        names.push(name);
        drop(walked.update(Action::Swipe(Direction::Left)));
    }
    names
}

/// A state dealt `names` for a commander deck that has landed, with the deck's ID.
fn dealt(names: &[&str]) -> (State, Uuid) {
    dealt_cards(names.iter().map(|n| card(n)).collect())
}

/// [`dealt`] with the cards themselves.
fn dealt_cards(cards: Vec<Card>) -> (State, Uuid) {
    let built = commander_deck(&[]);
    let deck_id = built.deck_profile.id;
    let mut state = State::new();
    let effects = state.update(Action::Deal { deck_id, cards });
    let ticket = ticket_of(&effects);
    let landed = state.update(Action::DeckLoaded {
        ticket,
        deck: Box::new(built),
    });
    assert_eq!(landed, NOTHING);
    (state, deck_id)
}

/// Whether `effects` asks for a search, a page or a skip, or records the pile's end.
fn asks_the_search(effects: &[Effect]) -> bool {
    effects.iter().any(|e| {
        matches!(
            e,
            Effect::Search { .. }
                | Effect::LoadMore { .. }
                | Effect::SkipCard { .. }
                | Effect::UnskipCard { .. }
                | Effect::PileEnd { .. }
                | Effect::Rerun
                | Effect::SetFilter(_)
        )
    })
}

#[test]
fn dealing_five_cards_asks_for_no_search() {
    let built = commander_deck(&[]);
    let deck_id = built.deck_profile.id;
    let mut state = State::new();
    let effects = state.update(Action::Deal {
        deck_id,
        cards: ["A", "B", "C", "D", "E"].iter().map(|n| card(n)).collect(),
    });
    let [
        Effect::FetchDeck {
            ticket,
            deck_id: fetched,
        },
    ] = effects.as_slice()
    else {
        panic!("{effects:?}");
    };
    assert_eq!(*fetched, deck_id);
    assert!(state.is_dealt());
    assert!(matches!(state.pile(), Pile::Cards));
    assert_eq!(top(&state).as_deref(), Some("A"));
    let landed = state.update(Action::DeckLoaded {
        ticket: *ticket,
        deck: Box::new(built),
    });
    assert_eq!(landed, NOTHING, "the deck asks for no filter and no search");
    let filter = state.filter().clone();
    assert_eq!(state.update(Action::Filter(filter)), NOTHING);
    assert_eq!(state.update(Action::Refresh), NOTHING);
    assert_eq!(state.update(Action::ToggleSynergy), NOTHING);
    let picked = state.update(Action::PickSource {
        source: Source::Maybeboard,
        remembered: None,
    });
    assert_eq!(picked, NOTHING);
    assert_eq!(state.source(), Source::Search);
    assert!(!state.shows_synergy(), "a commander deck shows no Synergy");
    assert_eq!(names_ahead(&state), ["A", "B", "C", "D", "E"]);
    assert!(state.parked().is_none());
}

#[test]
fn a_right_swipe_on_a_dealt_pile_adds_the_card() {
    let (mut state, deck_id) = dealt(&["A", "B", "C", "D", "E"]);
    let effects = state.update(Action::Swipe(Direction::Right));
    let Some(Effect::AddCard {
        card,
        board,
        deck_id: added_to,
        ..
    }) = effects.first()
    else {
        panic!("{effects:?}");
    };
    assert_eq!(card.scryfall_data.name, "A");
    assert_eq!(*board, Board::Deck);
    assert_eq!(*added_to, deck_id);
    assert_eq!(
        toasts(&effects)[0],
        Toast::quick(ToastKind::Success, ADDED_TO_DECK)
    );
    assert!(!asks_the_search(&effects), "{effects:?}");
    assert_eq!(top(&state).as_deref(), Some("B"));
    assert_eq!(state.swipes(), 1);
    let last = state
        .last_swipe()
        .map(|(c, a)| (c.scryfall_data.name.clone(), a));
    assert_eq!(last, Some(("A".to_owned(), AddAction::Add)));
    // Undone while it is out, the add is taken back as Search takes one back.
    let undone = state.update(Action::Undo);
    assert!(matches!(
        undone.first(),
        Some(Effect::Enter {
            pile: Source::Search,
            from: Direction::Right
        })
    ));
    assert_eq!(top(&state).as_deref(), Some("A"));
    assert_eq!(state.swipes(), 0);
    assert_eq!(state.last_swipe(), None);
}

#[test]
fn a_landed_add_on_a_dealt_pile_records_its_undo_and_claims_it_back() {
    let (mut state, _) = dealt(&["A", "B"]);
    let effects = state.update(Action::Swipe(Direction::Right));
    let Some(Effect::AddCard { card, .. }) = effects.first() else {
        panic!("{effects:?}");
    };
    let card_id = card.scryfall_data.id;
    let deck_card = Box::new(serving_deck_card(card));
    let ticket = ticket_of(&effects);
    let landed = state.update(Action::Added { ticket, deck_card });
    assert!(
        matches!(landed.as_slice(), [Effect::RecordUndo { .. }]),
        "{landed:?}"
    );
    let undone = state.update(Action::Undo);
    assert!(
        undone.iter().any(|e| matches!(
            e,
            Effect::TakeUndo { claim: UndoClaim::Added { card_id: claimed }, .. }
                if *claimed == card_id
        )),
        "{undone:?}"
    );
}

#[test]
fn a_left_swipe_on_a_dealt_pile_writes_no_skip_and_its_undo_no_unskip() {
    let (mut state, _) = dealt(&["A", "B", "C", "D", "E"]);
    let effects = state.update(Action::Swipe(Direction::Left));
    assert_eq!(effects, [confirm(ToastKind::Info, SKIPPED)]);
    assert_eq!(top(&state).as_deref(), Some("B"));
    assert_eq!(state.swipes(), 1);
    let last = state
        .last_swipe()
        .map(|(c, a)| (c.scryfall_data.name.clone(), a));
    assert_eq!(last, Some(("A".to_owned(), AddAction::Skip)));
    assert!(state.can_undo());
    let undone = state.update(Action::Undo);
    assert_eq!(
        undone,
        [
            Effect::Enter {
                pile: Source::Search,
                from: Direction::Left
            },
            confirm(ToastKind::Info, UNDID_SKIP)
        ]
    );
    assert_eq!(top(&state).as_deref(), Some("A"));
    assert_eq!(state.swipes(), 0);
}

#[test]
fn dealing_a_longer_list_keeps_the_top_card_and_appends() {
    let held = vec![card("A"), card("B"), card("C")];
    let (mut state, deck_id) = dealt_cards(held.clone());
    drop(state.update(Action::Swipe(Direction::Left)));
    assert_eq!(top(&state).as_deref(), Some("B"));
    // The longer list names the old cards in another order: the ones dealt already stay put.
    let mut longer = vec![card("D"), card("E")];
    longer.extend(held.iter().rev().cloned());
    longer.push(card("F"));
    let effects = state.update(Action::Deal {
        deck_id,
        cards: longer,
    });
    assert_eq!(effects, NOTHING);
    assert_eq!(names_ahead(&state), ["B", "C", "D", "E", "F"]);
    assert_eq!(state.swipes(), 1, "the passed card stays passed");
    // An unswiped card the list no longer names leaves; the swiped one stays for undo.
    let shorter: Vec<Card> = held.iter().skip(1).take(1).cloned().collect();
    assert_eq!(
        state.update(Action::Deal {
            deck_id,
            cards: shorter,
        }),
        NOTHING
    );
    assert_eq!(names_ahead(&state), ["B"]);
    drop(state.update(Action::Undo));
    assert_eq!(top(&state).as_deref(), Some("A"));
}

#[test]
fn an_up_swipe_on_a_dealt_pile_does_nothing() {
    let (mut state, _) = dealt(&["A", "B"]);
    assert!(!state.takes_up());
    assert_eq!(state.update(Action::Swipe(Direction::Up)), NOTHING);
    assert_eq!(top(&state).as_deref(), Some("A"));
    assert_eq!(state.swipes(), 0);
    assert!(!state.can_undo());
}

#[test]
fn the_end_of_a_dealt_list_loads_no_more() {
    let (mut state, _) = dealt(&["A", "B", "C", "D", "E"]);
    for side in [
        Direction::Left,
        Direction::Right,
        Direction::Left,
        Direction::Right,
        Direction::Left,
    ] {
        let effects = state.update(Action::Swipe(side));
        assert!(!asks_the_search(&effects), "{effects:?}");
    }
    assert!(matches!(state.pile(), Pile::End));
    assert_eq!(state.current(), None);
    assert_eq!(state.swipes(), 5);
    assert_eq!(state.update(Action::Swipe(Direction::Left)), NOTHING);
    assert_eq!(state.update(Action::Swipe(Direction::Right)), NOTHING);
    assert_eq!(state.update(Action::Retry), NOTHING);
    assert_eq!(state.load_failure(), None);
    let undone = state.update(Action::Undo);
    assert!(!asks_the_search(&undone), "{undone:?}");
    assert_eq!(top(&state).as_deref(), Some("E"));
}

#[test]
fn a_load_after_a_deal_searches_again() {
    let (mut state, deck_id) = dealt(&["A"]);
    let effects = state.update(Action::Load {
        deck_id,
        filter: None,
        parked: None,
    });
    assert!(!state.is_dealt());
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::FetchDeck { .. })),
        "{effects:?}"
    );
    assert!(state.takes_up());
}

/// How many cards the deck counts.
fn counted(state: &State) -> i64 {
    state.fill().expect("the deck's format has a size").count
}

/// The add of `First`, landed, with its deck row.
fn landed_first(state: &mut State) -> UndoAction {
    let ticket = write_of(&state.update(Action::Swipe(Direction::Right)));
    let landed = land_add(state, ticket);
    let [Effect::RecordUndo { action, .. }] = landed.as_slice() else {
        panic!("an add that lands is logged: {landed:?}");
    };
    action.clone()
}

/// Answers the add holding `ticket` with the row it made.
fn land_add(state: &mut State, ticket: Ticket) -> Vec<Effect> {
    let card = state.card_out(ticket).unwrap().clone();
    let row =
        write_repeat::landed_deck_card(state.deck_id().unwrap(), &add_request(&card, Board::Deck))
            .unwrap();
    state.update(Action::Added {
        ticket,
        deck_card: Box::new(row),
    })
}

/// Presses Undo on a landed add and sends its delete; the delete's ticket.
fn send_undo(state: &mut State, entry: &UndoAction) -> Ticket {
    let taking = state.update(Action::Undo);
    let claim = taking.iter().find_map(|e| {
        if let Effect::TakeUndo { ticket, .. } = e {
            Some(*ticket)
        } else {
            None
        }
    });
    write_of(&state.update(Action::Taken {
        ticket: claim.expect("a landed add's undo asks for its entry"),
        taken: Some(entry.clone()),
    }))
}

#[test]
fn a_refused_undo_of_an_add_puts_the_swipe_back_and_can_be_tried_again() {
    let mut state = two_dealt();
    let entry = landed_first(&mut state);
    let before = counted(&state);
    let ticket = send_undo(&mut state, &entry);
    let refused = state.update(Action::Failed { ticket });
    assert!(
        refused
            .iter()
            .any(|e| matches!(e, Effect::RecordUndo { action, .. } if *action == entry))
    );
    assert_eq!(top(&state).as_deref(), Some("Second"));
    assert_eq!(counted(&state), before, "the deck still holds it");
    let ticket = send_undo(&mut state, &entry);
    let _effects = state.update(Action::Landed { ticket });
    assert_eq!(top(&state).as_deref(), Some("First"));
}

#[test]
fn a_refused_undo_of_a_skip_puts_the_swipe_back_and_can_be_tried_again() {
    let mut state = two_dealt();
    let skipping = state.update(Action::Swipe(Direction::Left));
    let _effects = state.update(Action::Landed {
        ticket: write_of(&skipping),
    });
    for _ in 0..2 {
        let undone = state.update(Action::Undo);
        let oracle_id = undone.iter().find_map(|e| {
            if let Effect::UnskipCard { oracle_id, .. } = e {
                Some(*oracle_id)
            } else {
                None
            }
        });
        assert_eq!(top(&state).as_deref(), Some("First"));
        let skip = Reversal::Skip(oracle_id.expect("each press sends the delete"));
        let _effects = state.update(Action::ReversalRefused(skip));
        assert_eq!(top(&state).as_deref(), Some("Second"));
        assert!(state.can_undo());
    }
}

#[test]
fn a_refused_delete_of_an_add_undone_while_out_counts_it_back_in() {
    let mut state = two_dealt();
    let ticket = write_of(&state.update(Action::Swipe(Direction::Right)));
    let added = counted(&state);
    let card_id = state.card_out(ticket).unwrap().scryfall_data.id;
    let _effects = state.update(Action::Undo);
    let _effects = land_add(&mut state, ticket);
    let refused = state.update(Action::ReversalRefused(Reversal::Add(card_id)));
    let entry = refused.iter().find_map(|e| {
        if let Effect::RecordUndo { action, .. } = e {
            Some(action.clone())
        } else {
            None
        }
    });
    assert_eq!(top(&state).as_deref(), Some("Second"));
    assert_eq!(counted(&state), added);
    let _sent = send_undo(&mut state, &entry.expect("the add is logged"));
}

#[test]
fn a_refused_undo_of_a_move_takes_the_card_off_maybe_again() {
    let mut state = maybeboard_of_one();
    let promoted = state.update(Action::Swipe(Direction::Right));
    let _effects = state.update(Action::Undo);
    let landed = state.update(Action::Landed {
        ticket: ticket_of(&promoted),
    });
    let refused = state.update(Action::Failed {
        ticket: ticket_of(&landed),
    });
    assert!(
        refused.iter().any(|e| matches!(
            e,
            Effect::RecordUndo {
                action: UndoAction::MovedBoard { .. },
                ..
            }
        )),
        "{refused:?}"
    );
    assert_eq!(top(&state), None, "the card is on the main deck");
    let again = state.update(Action::Undo);
    assert!(again.iter().any(|e| matches!(e, Effect::TakeUndo { .. })));
}

#[test]
fn two_refused_undos_put_both_swipes_back() {
    let mut state = two_dealt();
    let first = landed_first(&mut state);
    let second = landed_first(&mut state);
    let undo_second = send_undo(&mut state, &second);
    let undo_first = send_undo(&mut state, &first);
    let _effects = state.update(Action::Failed {
        ticket: undo_second,
    });
    assert_eq!(top(&state).as_deref(), Some("First"), "its own undo is out");
    let _effects = state.update(Action::Failed { ticket: undo_first });
    assert_eq!(top(&state), None);
    let _effects = state.update(Action::Undo);
    let _effects = state.update(Action::Undo);
    assert!(!state.can_undo(), "both swipes were there to undo");
}

/// A state whose first add, undone while it was out, has its delete out, and the add of the same
/// card made again since to `again`. Returns the newer add's ticket and the card's ID.
fn added_again_behind_the_delete(again: Direction) -> (State, Ticket, Uuid) {
    let mut state = two_dealt();
    let first = write_of(&state.update(Action::Swipe(Direction::Right)));
    let card_id = state.card_out(first).unwrap().scryfall_data.id;
    let _undone = state.update(Action::Undo);
    let landed = land_add(&mut state, first);
    assert!(matches!(
        landed.as_slice(),
        [Effect::DeleteUndoneAdd { .. }]
    ));
    let again = write_of(&state.update(Action::Swipe(again)));
    (state, again, card_id)
}

#[test]
fn an_add_again_behind_a_refused_delete_counts_once_and_can_be_undone() {
    let empty = counted(&two_dealt());
    let (mut state, again, card_id) = added_again_behind_the_delete(Direction::Right);
    let refused = state.update(Action::ReversalRefused(Reversal::Add(card_id)));
    let entry = refused.iter().find_map(|e| {
        if let Effect::RecordUndo { action, .. } = e {
            Some(action.clone())
        } else {
            None
        }
    });
    assert_eq!(counted(&state), empty + 1, "one copy");
    let settled = state.update(Action::AlreadyIn { ticket: again });
    assert_eq!(settled, NOTHING, "the card is where the swipe put it");
    assert_eq!(top(&state).as_deref(), Some("Second"));
    assert_eq!(counted(&state), empty + 1);
    let delete = send_undo(&mut state, &entry.expect("the add is logged"));
    let _landed = state.update(Action::Landed { ticket: delete });
    assert_eq!(top(&state).as_deref(), Some("First"));
    assert_eq!(counted(&state), empty);
    assert!(!state.can_undo(), "it was one swipe");
}

#[test]
fn an_add_again_that_fails_behind_a_refused_delete_leaves_the_first_add() {
    let empty = counted(&two_dealt());
    let (mut state, again, card_id) = added_again_behind_the_delete(Direction::Right);
    let _refused = state.update(Action::ReversalRefused(Reversal::Add(card_id)));
    let _failed = state.update(Action::Failed { ticket: again });
    assert_eq!(top(&state).as_deref(), Some("Second"));
    assert_eq!(counted(&state), empty + 1);
    assert!(state.can_undo());
}

#[test]
fn an_add_again_to_maybe_behind_a_refused_delete_says_it_stayed_on_the_deck() {
    let empty = counted(&two_dealt());
    let (mut state, again, card_id) = added_again_behind_the_delete(Direction::Up);
    let _refused = state.update(Action::ReversalRefused(Reversal::Add(card_id)));
    let settled = state.update(Action::AlreadyIn { ticket: again });
    assert_eq!(
        settled,
        [Effect::Quiet(Toast::quick(ToastKind::Error, NOT_ADDED))]
    );
    assert_eq!(counted(&state), empty + 1);
    let last = state.last_swipe().map(|(_, action)| action);
    assert_eq!(last, Some(AddAction::Add));
}

#[test]
fn an_add_again_ahead_of_a_refused_delete_goes_back_behind_the_pile() {
    let without = serving(&[card("A"), card("B")]).fill();
    let (mut state, again) = added_again_before_the_answer();
    let with_it = state.fill();
    let _refused = state.update(Action::AlreadyIn { ticket: again });
    let card_id = state.stack.current().unwrap().scryfall_data.id;
    assert_eq!(state.fill(), without);
    let _refused = state.update(Action::ReversalRefused(Reversal::Add(card_id)));
    assert_eq!(top(&state).as_deref(), Some("B"));
    assert_eq!(state.fill(), with_it);
    assert!(state.can_undo());
}

#[test]
fn an_add_again_while_a_refused_undo_is_out_counts_the_card_once() {
    let mut state = two_dealt();
    let entry = landed_first(&mut state);
    let with_it = counted(&state);
    let delete = send_undo(&mut state, &entry);
    let again = write_of(&state.update(Action::Swipe(Direction::Right)));
    let _refused = state.update(Action::Failed { ticket: delete });
    assert_eq!(counted(&state), with_it, "the deck still holds it");
    let settled = state.update(Action::AlreadyIn { ticket: again });
    assert_eq!(settled, NOTHING);
    assert_eq!(counted(&state), with_it, "one copy, counted once");
    assert_eq!(top(&state).as_deref(), Some("Second"));
    assert!(state.can_undo());
}
