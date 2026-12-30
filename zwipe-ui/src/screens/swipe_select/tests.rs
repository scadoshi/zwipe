use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_core::domain::card::scryfall_data::legalities::LegalityKind;
use zwipe_core::domain::card::search_card::card_filter::card_sort_key::CardSortKey;
use zwipe_core::http::contracts::suggestions::{HttpSharedTag, HttpSuggestionReasons, RankedBy};

use super::*;
use crate::test_support::card;

/// The window of an overlay with no card to show.
const NO_CARDS: &[Card] = &[];

/// Cards named `names`.
fn cards(names: &[&str]) -> Vec<Card> {
    names.iter().map(|n| card(n)).collect()
}

/// The names of `cards`, for readable assertions.
fn names(cards: &[Card]) -> Vec<&str> {
    cards
        .iter()
        .map(|c| c.scryfall_data.name.as_str())
        .collect()
}

/// `Open` for `mode` with an empty filter, no pile and no exclusions.
fn open(mode: Mode) -> Action {
    Action::Open {
        mode: Some(mode),
        filter: CardQueryBuilder::new(),
        deck_count: 0,
        excluded: HashSet::new(),
        from: false,
    }
}

/// The ticket and query of the one search among `effects`.
fn search_of(effects: &[Effect]) -> (Ticket, CardQuery) {
    let found: Vec<(Ticket, CardQuery)> = effects
        .iter()
        .filter_map(|e| {
            if let Effect::SearchCommanders { ticket, query } | Effect::LoadMore { ticket, query } =
                e
            {
                Some((*ticket, (**query).clone()))
            } else {
                None
            }
        })
        .collect();
    let [one] = found.as_slice() else {
        panic!("one search: {effects:?}");
    };
    one.clone()
}

/// The ticket of the one search among `effects`.
fn ticket_of(effects: &[Effect]) -> Ticket {
    search_of(effects).0
}

/// The search `mode` sends for the empty filter at `offset`.
fn want_query(mode: &Mode, offset: u32) -> CardQuery {
    let mut builder = CardQueryBuilder::new();
    mode.apply(&mut builder);
    builder.set_is_token(false);
    builder.set_limit(PAGE_SIZE);
    builder.set_offset(offset);
    builder.build().unwrap()
}

/// A commander overlay holding `pile` from its first page.
fn loaded(pile: &[Card]) -> State {
    let mut state = State::new();
    let ticket = ticket_of(&state.update(open(Mode::Commander(Format::Commander))));
    let effects = state.update(Action::Found {
        ticket,
        cards: pile.to_vec(),
    });
    if pile.is_empty() {
        assert!(
            effects.is_empty(),
            "an empty pile says so in place of the card: {effects:?}"
        );
        assert_eq!(state.message().as_deref(), Some("No commanders to show"));
    } else {
        assert!(
            effects.is_empty(),
            "a full page asks for nothing: {effects:?}"
        );
    }
    state
}

/// Twenty-five commanders, a full first page.
fn full_page() -> Vec<Card> {
    (0..25).map(|i| card(&format!("Commander {i}"))).collect()
}

/// A suggestion of a card named `name`.
fn suggestion(name: &str) -> HttpCommanderSuggestion {
    HttpCommanderSuggestion {
        card: card(name),
        reasons: HttpSuggestionReasons {
            tags: Vec::new(),
            colors: Vec::new(),
        },
    }
}

/// The ticket and request of the one deal among `effects`.
fn deal_of(effects: &[Effect]) -> (Ticket, HttpCommanderDeal) {
    let deals: Vec<(Ticket, HttpCommanderDeal)> = effects
        .iter()
        .filter_map(|e| {
            if let Effect::DealCommanders { ticket, request } = e {
                Some((*ticket, (**request).clone()))
            } else {
                None
            }
        })
        .collect();
    let [one] = deals.as_slice() else {
        panic!("one deal: {effects:?}");
    };
    one.clone()
}

/// The page `suggestions` landing for `ticket`.
fn dealt(ticket: Ticket, suggestions: Vec<HttpCommanderSuggestion>) -> Action {
    Action::Dealt {
        ticket,
        reply: Ok(HttpCommanderDealPage {
            suggestions,
            ranked_by: RankedBy::Playstyle,
        }),
    }
}

/// `Open` for the suggested pile, counting reasons against three decks.
fn open_suggested() -> Action {
    Action::Open {
        mode: Some(Mode::Suggested),
        filter: CardQueryBuilder::new(),
        deck_count: 3,
        excluded: HashSet::new(),
        from: false,
    }
}

/// A suggested overlay whose first page dealt `pile`.
fn suggested(pile: Vec<HttpCommanderSuggestion>) -> State {
    let mut state = State::new();
    let (ticket, _) = deal_of(&state.update(open_suggested()));
    let _ = state.update(dealt(ticket, pile));
    state
}

fn toast(effect: &Effect) -> &Toast {
    match effect {
        Effect::Toast(toast) | Effect::Confirm(toast) | Effect::Quiet(toast) => toast,
        other @ (Effect::OfferHint(_)
        | Effect::SearchCommanders { .. }
        | Effect::LoadMore { .. }
        | Effect::LoadMaybeboard { .. }
        | Effect::DealCommanders { .. }
        | Effect::DismissCommander(_)
        | Effect::UndismissCommander(_)
        | Effect::AddMaybeboardCard { .. }
        | Effect::RemoveMaybeboardCard { .. }
        | Effect::Enter(_)
        | Effect::Pick(_)
        | Effect::Navigate(_)) => panic!("not a toast: {other:?}"),
    }
}

#[test]
fn the_overlay_starts_empty_with_no_mode() {
    let state = State::new();
    assert_eq!(state.status(), Status::Empty);
    assert_eq!(state.mode(), None);
    assert_eq!(state.title(), TITLE);
    assert_eq!(state.noun(), "card");
    assert!(!state.can_save());
    assert_eq!(state.window(), NO_CARDS);
    assert_eq!(state.message(), None);
}

#[test]
fn opening_offers_the_hint_and_searches_the_first_page() {
    let mut state = State::new();
    let mode = Mode::Commander(Format::Commander);
    let effects = state.update(open(mode.clone()));
    assert!(matches!(
        effects.as_slice(),
        [
            Effect::OfferHint(OneTimeHint::SwipeSelect),
            Effect::SearchCommanders { .. }
        ]
    ));
    assert_eq!(search_of(&effects).1, want_query(&mode, 0));
    assert_eq!(state.status(), Status::Loading);
}

#[test]
fn the_hint_is_offered_on_the_first_open_only() {
    let mut state = loaded(&cards(&["Krenko"]));
    let effects = state.update(open(Mode::Partner(None)));
    assert!(
        !effects.iter().any(|e| matches!(e, Effect::OfferHint(_))),
        "{effects:?}"
    );
}

#[test]
fn each_mode_adds_its_constraint_and_noun() {
    let colors: Colors = [Color::Blue].into_iter().collect();
    let cases = [
        (Mode::Commander(Format::Commander), "commander", true),
        (Mode::Commander(Format::Oathbreaker), "oathbreaker", true),
        (Mode::Partner(None), "partner", true),
        (Mode::Background, "background", false),
        (Mode::SignatureSpell(colors), "signature spell", false),
    ];
    for (mode, noun, saves) in cases {
        let mut state = State::new();
        let effects = state.update(open(mode.clone()));
        assert_eq!(search_of(&effects).1, want_query(&mode, 0), "{mode:?}");
        assert_eq!(state.noun(), noun, "{mode:?}");
        assert_eq!(state.can_save(), saves, "{mode:?}");
    }
    assert!(Mode::Suggested.saves());
    assert_eq!(Mode::Suggested.noun(), "commander");
}

#[test]
fn an_empty_first_page_is_empty_and_spent() {
    let mut state = loaded(&[]);
    assert_eq!(state.status(), Status::Empty);
    assert_eq!(state.update(Action::Skip), Vec::new(), "no card to skip");
}

#[test]
fn a_failed_search_shows_failed_and_a_reopen_tries_again() {
    let mut state = State::new();
    let mode = Mode::Commander(Format::Commander);
    let ticket = ticket_of(&state.update(open(mode.clone())));
    assert_eq!(state.update(Action::Failed { ticket }), Vec::new());
    assert_eq!(state.status(), Status::Failed);
    let effects = state.update(open(mode));
    let _ = ticket_of(&effects);
    assert_eq!(state.status(), Status::Loading);
}

#[test]
fn a_reopen_with_the_same_mode_keeps_the_pile_and_its_place() {
    let mut state = loaded(&cards(&["Krenko", "Narset"]));
    let _ = state.update(Action::Skip);
    let effects = state.update(open(Mode::Commander(Format::Commander)));
    assert_eq!(effects, Vec::new());
    assert_eq!(names(state.window()), ["Narset"]);
}

#[test]
fn a_reopen_with_another_mode_deals_afresh() {
    let mut state = loaded(&cards(&["Krenko"]));
    let effects = state.update(open(Mode::Commander(Format::Oathbreaker)));
    let _ = ticket_of(&effects);
    assert_eq!(state.status(), Status::Loading);
    assert_eq!(state.window(), NO_CARDS);
}

#[test]
fn opening_with_no_mode_deals_nothing() {
    let mut state = State::new();
    let effects = state.update(Action::Open {
        mode: None,
        filter: CardQueryBuilder::new(),
        deck_count: 0,
        excluded: HashSet::new(),
        from: false,
    });
    assert_eq!(effects, vec![Effect::OfferHint(OneTimeHint::SwipeSelect)]);
    assert_eq!(state.status(), Status::Empty);
}

/// [`open`] with no mode, as a signature spell pile whose oathbreaker was cleared.
fn open_with_no_mode() -> Action {
    Action::Open {
        mode: None,
        filter: CardQueryBuilder::new(),
        deck_count: 0,
        excluded: HashSet::new(),
        from: false,
    }
}

#[test]
fn opening_with_no_mode_clears_the_last_pile_without_a_toast() {
    let mut state = loaded(&cards(&["Krenko", "Narset"]));
    let _ = state.update(Action::Skip);
    assert_eq!(state.update(open_with_no_mode()), Vec::new());
    assert_eq!(state.status(), Status::Empty);
    assert_eq!(state.window(), NO_CARDS);
    assert!(!state.can_undo());
    let effects = state.update(open(Mode::Commander(Format::Commander)));
    let _ = ticket_of(&effects);
    assert_eq!(state.status(), Status::Loading, "the same mode deals again");
}

#[test]
fn a_page_that_lands_after_the_mode_went_is_ignored() {
    let mut state = State::new();
    let ticket = ticket_of(&state.update(open(Mode::Partner(None))));
    assert_eq!(state.update(open_with_no_mode()), Vec::new());
    assert_eq!(
        state.update(Action::Found {
            ticket,
            cards: cards(&["Stale"])
        }),
        Vec::new()
    );
    assert_eq!(state.window(), NO_CARDS);
}

#[test]
fn a_late_reply_is_ignored() {
    let mut state = State::new();
    let older = ticket_of(&state.update(open(Mode::Partner(None))));
    let newer = ticket_of(&state.update(Action::Refresh(CardQueryBuilder::new())));
    assert_eq!(
        state.update(Action::Found {
            ticket: older,
            cards: cards(&["Stale"])
        }),
        Vec::new()
    );
    assert_eq!(state.update(Action::Failed { ticket: older }), Vec::new());
    assert_eq!(
        state.status(),
        Status::Loading,
        "the newer search is still out"
    );
    let _ = state.update(Action::Found {
        ticket: newer,
        cards: cards(&["Fresh"]),
    });
    assert_eq!(names(state.window()), ["Fresh"]);
}

#[test]
fn a_late_page_of_an_older_pile_is_ignored() {
    let mut pile = full_page();
    pile.truncate(6);
    let mut state = loaded(&pile);
    let more = ticket_of(&state.update(Action::Skip));
    let _ = state.update(Action::Filter(CardQueryBuilder::new()));
    assert_eq!(
        state.update(Action::Found {
            ticket: more,
            cards: cards(&["Stale"])
        }),
        Vec::new()
    );
    assert_eq!(state.window(), NO_CARDS);
}

#[test]
fn refresh_toasts_then_searches_again_from_the_top() {
    let mut state = loaded(&cards(&["Krenko", "Narset"]));
    let _ = state.update(Action::Skip);
    let mut filter = CardQueryBuilder::new();
    filter.set_sort(CardSortKey::Name);
    let effects = state.update(Action::Refresh(filter));
    assert_eq!(
        *toast(&effects[0]),
        Toast::quick(ToastKind::Info, STACK_REFRESHED)
    );
    let (ticket, query) = search_of(&effects);
    assert_eq!(
        query.sort(),
        Some(CardSortKey::Name),
        "the new filter searches"
    );
    let _ = state.update(Action::Found {
        ticket,
        cards: cards(&["Talrand"]),
    });
    assert_eq!(names(state.window()), ["Talrand"]);
    assert_eq!(
        state.update(Action::Undo),
        vec![Effect::Toast(Toast::normal(
            ToastKind::Info,
            NOTHING_TO_UNDO
        ))],
        "a fresh deal forgets the swipes"
    );
}

#[test]
fn an_applied_filter_searches_again() {
    let mut state = loaded(&cards(&["Krenko"]));
    let effects = state.update(Action::Filter(CardQueryBuilder::new()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::SearchCommanders { .. }]
    ));
    assert_eq!(state.status(), Status::Loading);
}

#[test]
fn excluded_oracle_ids_stay_out_of_the_pile() {
    let pile = cards(&["Krenko", "Narset"]);
    let mut state = State::new();
    let ticket = ticket_of(&state.update(Action::Open {
        mode: Some(Mode::Commander(Format::Commander)),
        filter: CardQueryBuilder::new(),
        deck_count: 0,
        excluded: pile[0].scryfall_data.oracle_id.into_iter().collect(),
        from: false,
    }));
    let _ = state.update(Action::Found {
        ticket,
        cards: pile,
    });
    assert_eq!(names(state.window()), ["Narset"]);
}

#[test]
fn a_kept_pile_drops_a_commander_saved_since_it_was_dealt() {
    let pile = cards(&["Krenko", "Narset", "Meren"]);
    let mut state = State::new();
    let mode = Mode::Commander(Format::Commander);
    let ticket = ticket_of(&state.update(open(mode.clone())));
    let _ = state.update(Action::Found {
        ticket,
        cards: pile.clone(),
    });
    let _ = state.update(Action::Skip);
    assert_eq!(names(state.window()), ["Narset", "Meren"]);
    let reopened = state.update(Action::Open {
        mode: Some(mode),
        filter: CardQueryBuilder::new(),
        deck_count: 0,
        excluded: pile
            .iter()
            .filter(|c| c.scryfall_data.name != "Narset")
            .filter_map(|c| c.scryfall_data.oracle_id)
            .collect(),
        from: false,
    });
    assert!(reopened.is_empty(), "the pile is kept: {reopened:?}");
    assert_eq!(
        names(state.window()),
        ["Narset"],
        "the saved one is dropped"
    );
    let _ = state.update(Action::Undo);
    assert_eq!(
        names(state.window()),
        ["Krenko", "Narset"],
        "a card already swiped stays for undo"
    );
}

#[test]
fn a_first_page_all_excluded_pulls_the_next() {
    let pile = cards(&["Krenko"]);
    let mut state = State::new();
    let ticket = ticket_of(&state.update(Action::Open {
        mode: Some(Mode::Partner(None)),
        filter: CardQueryBuilder::new(),
        deck_count: 0,
        excluded: pile[0].scryfall_data.oracle_id.into_iter().collect(),
        from: false,
    }));
    let effects = state.update(Action::Found {
        ticket,
        cards: pile,
    });
    assert!(matches!(effects.as_slice(), [Effect::LoadMore { .. }]));
    assert_eq!(
        search_of(&effects).1,
        want_query(&Mode::Partner(None), PAGE_SIZE)
    );
    assert_eq!(state.status(), Status::Loading, "the next page is out");
}

#[test]
fn a_partner_pile_with_its_one_card_picked_says_it_is_empty() {
    let toothy = cards(&["Toothy, Imaginary Friend"]);
    let mut state = State::new();
    let ticket = ticket_of(&state.update(Action::Open {
        mode: Some(Mode::Partner(None)),
        filter: CardQueryBuilder::new(),
        deck_count: 0,
        excluded: toothy[0].scryfall_data.oracle_id.into_iter().collect(),
        from: false,
    }));
    let more = ticket_of(&state.update(Action::Found {
        ticket,
        cards: toothy,
    }));
    let effects = state.update(Action::Found {
        ticket: more,
        cards: Vec::new(),
    });
    assert_eq!(state.status(), Status::Empty);
    assert_eq!(state.message().as_deref(), Some("No partners to show"));
    assert!(
        effects.is_empty(),
        "the line says it, not a toast: {effects:?}"
    );
}

#[test]
fn an_empty_filtered_pile_blames_the_filter() {
    let mut filter = CardQueryBuilder::new();
    filter.set_name_contains("zzz");
    let mut state = State::new();
    let ticket = ticket_of(&state.update(Action::Open {
        mode: Some(Mode::Background),
        filter,
        deck_count: 0,
        excluded: HashSet::new(),
        from: false,
    }));
    let _ = state.update(Action::Found {
        ticket,
        cards: Vec::new(),
    });
    assert_eq!(
        state.message().as_deref(),
        Some("No backgrounds match your filters")
    );
}

#[test]
fn a_swipe_near_the_end_loads_the_next_page() {
    let mut state = loaded(&full_page());
    for _ in 0..19 {
        let effects = state.update(Action::Skip);
        assert!(
            !effects.iter().any(|e| matches!(e, Effect::LoadMore { .. })),
            "too early: {effects:?}"
        );
    }
    let effects = state.update(Action::Skip);
    let (ticket, query) = search_of(&effects);
    assert_eq!(
        query,
        want_query(&Mode::Commander(Format::Commander), PAGE_SIZE)
    );
    assert!(
        !state
            .update(Action::Skip)
            .iter()
            .any(|e| matches!(e, Effect::LoadMore { .. })),
        "one page at a time"
    );
    let _ = state.update(Action::Found {
        ticket,
        cards: cards(&["Talrand"]),
    });
    assert_eq!(
        state.window().len(),
        5,
        "four left of the first page and the new one"
    );
}

#[test]
fn a_page_of_cards_already_dealt_pulls_again_up_to_four_times() {
    let first = full_page();
    let mut state = loaded(&first);
    let mut ticket = (0..20)
        .filter_map(|_| {
            let effects = state.update(Action::Skip);
            effects
                .iter()
                .any(|e| matches!(e, Effect::LoadMore { .. }))
                .then(|| ticket_of(&effects))
        })
        .last()
        .unwrap();
    let repeat = vec![first[0].clone()];
    for pull in 2..=PAGE_PULLS {
        let effects = state.update(Action::Found {
            ticket,
            cards: repeat.clone(),
        });
        let (next, query) = search_of(&effects);
        let offset = u32::try_from(pull).unwrap() * PAGE_SIZE;
        assert_eq!(
            query,
            want_query(&Mode::Commander(Format::Commander), offset)
        );
        ticket = next;
    }
    assert_eq!(
        state.update(Action::Found {
            ticket,
            cards: repeat
        }),
        Vec::new(),
        "the fourth pull is the last"
    );
    assert_eq!(state.status(), Status::Loaded);
    let effects = state.update(Action::Skip);
    let _ = ticket_of(&effects);
}

#[test]
fn an_empty_next_page_spends_the_pile() {
    let mut state = loaded(&full_page());
    let ticket = (0..20)
        .filter_map(|_| {
            let effects = state.update(Action::Skip);
            effects
                .iter()
                .any(|e| matches!(e, Effect::LoadMore { .. }))
                .then(|| ticket_of(&effects))
        })
        .last()
        .unwrap();
    let _ = state.update(Action::Found {
        ticket,
        cards: Vec::new(),
    });
    for _ in 0..5 {
        let effects = state.update(Action::Skip);
        assert!(!effects.iter().any(|e| matches!(e, Effect::LoadMore { .. })));
    }
    assert_eq!(state.status(), Status::Empty);
}

#[test]
fn a_failed_next_page_with_no_card_left_shows_failed_not_spent() {
    let mut state = loaded(&cards(&["Krenko"]));
    let ticket = ticket_of(&state.update(Action::Skip));
    assert_eq!(state.status(), Status::Loading);
    let effects = state.update(Action::Failed { ticket });
    assert_eq!(state.status(), Status::Failed);
    assert_eq!(
        effects,
        Vec::new(),
        "no \"no cards left\" for a page that never came"
    );
}

#[test]
fn a_failed_first_search_offers_retry_which_searches_from_the_top() {
    let mut state = State::new();
    let mode = Mode::Commander(Format::Commander);
    let ticket = ticket_of(&state.update(open(mode.clone())));
    assert_eq!(state.update(Action::Failed { ticket }), Vec::new());
    assert_eq!(state.status(), Status::Failed);

    let effects = state.update(Action::Retry);
    let (ticket, query) = search_of(&effects);
    assert!(
        matches!(effects.as_slice(), [Effect::SearchCommanders { .. }]),
        "{effects:?}"
    );
    assert_eq!(query, want_query(&mode, 0));
    assert_eq!(state.status(), Status::Loading);
    let _ = state.update(Action::Found {
        ticket,
        cards: cards(&["Krenko"]),
    });
    assert_eq!(state.status(), Status::Loaded);
    assert_eq!(names(state.window()), ["Krenko"]);
}

#[test]
fn a_failed_next_page_offers_retry_which_asks_for_that_page_again() {
    let mut state = loaded(&cards(&["Krenko"]));
    let ticket = ticket_of(&state.update(Action::Skip));
    let _ = state.update(Action::Failed { ticket });

    let effects = state.update(Action::Retry);
    let (ticket, query) = search_of(&effects);
    assert!(
        matches!(effects.as_slice(), [Effect::LoadMore { .. }]),
        "{effects:?}"
    );
    assert_eq!(
        query,
        want_query(&Mode::Commander(Format::Commander), PAGE_SIZE)
    );
    let _ = state.update(Action::Found {
        ticket,
        cards: cards(&["Talrand"]),
    });
    assert_eq!(state.status(), Status::Loaded);
    assert_eq!(names(state.window()), ["Talrand"]);
}

#[test]
fn a_page_that_lands_after_a_failed_one_clears_the_failure() {
    let mut state = loaded(&full_page());
    let ticket = (0..20)
        .filter_map(|_| {
            let effects = state.update(Action::Skip);
            effects
                .iter()
                .any(|e| matches!(e, Effect::LoadMore { .. }))
                .then(|| ticket_of(&effects))
        })
        .last()
        .unwrap();
    let _ = state.update(Action::Failed { ticket });
    assert_eq!(state.status(), Status::Loaded);
    let ticket = ticket_of(&state.update(Action::Skip));
    let _ = state.update(Action::Found {
        ticket,
        cards: Vec::new(),
    });
    for _ in 0..5 {
        let _ = state.update(Action::Skip);
    }
    assert_eq!(
        state.status(),
        Status::Empty,
        "the pile ran out after a page landed: no load failed"
    );
}

#[test]
fn retry_with_nothing_failed_does_nothing() {
    let mut state = loaded(&cards(&["Krenko"]));
    assert_eq!(state.update(Action::Retry), Vec::new());
    let mut state = State::new();
    let _ = ticket_of(&state.update(open(Mode::Commander(Format::Commander))));
    assert_eq!(
        state.update(Action::Retry),
        Vec::new(),
        "the search is still out"
    );
}

#[test]
fn a_left_swipe_skips() {
    let mut state = loaded(&full_page());
    assert_eq!(
        state.update(Action::Skip),
        vec![Effect::Confirm(Toast::quick(ToastKind::Info, SKIPPED))]
    );
    assert_eq!(state.window()[0].scryfall_data.name, "Commander 1");
}

#[test]
fn a_right_swipe_toasts_and_hands_the_card_over() {
    let pile = cards(&["Krenko"]);
    let mut state = loaded(&pile);
    assert_eq!(
        state.update(Action::Choose),
        vec![
            Effect::Confirm(Toast::quick(ToastKind::Success, "Commander selected")),
            Effect::Pick(Box::new(pile[0].clone())),
        ]
    );
    let mut oathbreaker = State::new();
    let ticket = ticket_of(&oathbreaker.update(open(Mode::Commander(Format::Oathbreaker))));
    let _ = oathbreaker.update(Action::Found {
        ticket,
        cards: pile,
    });
    assert_eq!(
        *toast(&oathbreaker.update(Action::Choose)[0]),
        Toast::quick(ToastKind::Success, "Oathbreaker selected")
    );
}

#[test]
fn an_up_swipe_saves_and_toasts_once_it_lands() {
    let pile = full_page();
    let mut state = loaded(&pile);
    let effects = state.update(Action::Save);
    let [Effect::AddMaybeboardCard { ticket, oracle_id }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert_eq!(Some(*oracle_id), pile[0].scryfall_data.oracle_id);
    assert_eq!(
        state.window()[0].scryfall_data.name,
        "Commander 1",
        "the pile moves on"
    );
    assert_eq!(
        state.update(Action::Landed { ticket: *ticket }),
        vec![Effect::Confirm(Toast::new(
            ToastKind::Success,
            SAVED,
            MAYBEBOARD_TOAST
        ))]
    );
    assert_eq!(
        state.update(Action::Landed { ticket: *ticket }),
        Vec::new(),
        "once"
    );
}

#[test]
fn a_failed_save_names_the_card_and_puts_it_back_on_top() {
    let mut state = loaded(&full_page());
    let effects = state.update(Action::Save);
    let [Effect::AddMaybeboardCard { ticket, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert_eq!(
        state.update(Action::Failed { ticket: *ticket }),
        vec![
            Effect::Toast(Toast::normal(ToastKind::Error, save_failed("Commander 0"))),
            Effect::Quiet(Toast::quick(ToastKind::Error, NOT_SAVED)),
        ]
    );
    assert_eq!(
        state.window()[0].scryfall_data.name,
        "Commander 0",
        "back on top"
    );
    assert_eq!(
        state.update(Action::Undo),
        vec![Effect::Toast(Toast::normal(
            ToastKind::Info,
            NOTHING_TO_UNDO
        ))],
        "the failed save is no longer a swipe to undo"
    );
}

#[test]
fn a_save_s_failed_line_names_the_card_the_pile_moved_past() {
    let mut state = loaded(&full_page());
    let effects = state.update(Action::Save);
    let [Effect::AddMaybeboardCard { oracle_id, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    let _ = state.update(Action::Skip);
    assert_eq!(
        state.save_failed_line(*oracle_id),
        save_failed("Commander 0")
    );
    assert_eq!(
        state.save_failed_line(Uuid::nil()),
        SAVE_FAILED,
        "a card the pile no longer holds"
    );
}

#[test]
fn a_save_still_toasts_after_a_fresh_deal() {
    let mut state = loaded(&full_page());
    let effects = state.update(Action::Save);
    let [Effect::AddMaybeboardCard { ticket, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    let _ = state.update(Action::Refresh(CardQueryBuilder::new()));
    assert_eq!(state.update(Action::Landed { ticket: *ticket }).len(), 1);
}

#[test]
fn an_up_swipe_without_an_oracle_id_saves_nothing_and_moves_on() {
    let mut pile = full_page();
    pile[0].scryfall_data.oracle_id = None;
    let mut state = loaded(&pile);
    assert_eq!(
        state.update(Action::Save),
        vec![Effect::Toast(Toast::normal(ToastKind::Error, CANT_SAVE))]
    );
    assert_eq!(state.window()[0].scryfall_data.name, "Commander 1");
    assert_eq!(
        state.update(Action::Undo),
        vec![
            Effect::Enter(Direction::Up),
            Effect::Confirm(Toast::quick(ToastKind::Info, UNDID_SKIP)),
        ],
        "undo brings it back down from the top it left by, said as an undone skip"
    );
}

#[test]
fn modes_without_a_maybeboard_ignore_an_up_swipe() {
    let mut state = State::new();
    let ticket = ticket_of(&state.update(open(Mode::Background)));
    let _ = state.update(Action::Found {
        ticket,
        cards: cards(&["Raised by Giants"]),
    });
    assert_eq!(state.update(Action::Save), Vec::new());
    assert_eq!(state.window().len(), 1);
}

#[test]
fn undo_is_off_until_a_swipe_this_visit() {
    let mut state = loaded(&full_page());
    assert!(!state.can_undo());
    let _ = state.update(Action::Skip);
    assert!(state.can_undo());
    let _ = state.update(Action::Undo);
    assert!(!state.can_undo());
}

#[test]
fn undo_brings_a_skipped_card_back_from_the_left() {
    let mut state = loaded(&full_page());
    let _ = state.update(Action::Skip);
    assert_eq!(
        state.update(Action::Undo),
        vec![
            Effect::Enter(Direction::Left),
            Effect::Confirm(Toast::quick(ToastKind::Info, UNDID_SKIP)),
        ]
    );
    assert_eq!(state.window()[0].scryfall_data.name, "Commander 0");
}

#[test]
fn undoing_a_save_removes_it_and_toasts_once_it_lands() {
    let pile = full_page();
    let mut state = loaded(&pile);
    let _ = state.update(Action::Save);
    let effects = state.update(Action::Undo);
    // The card comes back down from the top, the side it left by.
    let [
        Effect::Enter(Direction::Up),
        Effect::RemoveMaybeboardCard { ticket, oracle_id },
    ] = effects.as_slice()
    else {
        panic!("{effects:?}");
    };
    assert_eq!(Some(*oracle_id), pile[0].scryfall_data.oracle_id);
    assert_eq!(
        state.update(Action::Landed { ticket: *ticket }),
        vec![Effect::Confirm(Toast::quick(ToastKind::Info, UNSAVED))]
    );
}

#[test]
fn a_printing_pick_swaps_the_card_on_top() {
    let mut state = loaded(&cards(&["Krenko", "Narset"]));
    let reprint = card("Krenko reprint");
    let _ = state.update(Action::PickPrinting(Box::new(reprint.clone())));
    assert_eq!(state.current(), Some(&reprint));
    assert_eq!(state.window().len(), 2);
}

#[test]
fn back_closes_the_overlay() {
    let mut state = loaded(&cards(&["Krenko"]));
    assert_eq!(
        state.update(Action::Back),
        vec![Effect::Navigate(Destination::Previous)]
    );
}

#[test]
fn the_suggested_pile_deals_the_merged_ranking() {
    let mut state = State::new();
    let effects = state.update(open_suggested());
    let (ticket, request) = deal_of(&effects);
    assert_eq!(request.limit, PAGE_SIZE);
    assert!(
        !request.keep_maybeboard,
        "Suggested leaves the maybeboard out"
    );
    assert_eq!(request.format, None);
    assert_eq!(state.status(), Status::Loading);
    let _ = state.update(dealt(
        ticket,
        vec![suggestion("Krenko"), suggestion("Narset")],
    ));
    assert_eq!(state.title(), SUGGESTED_HEADER);
    assert!(state.is_suggested());
    assert!(state.can_save());
    assert_eq!(names(state.window()), ["Krenko", "Narset"]);
    assert_eq!(state.deck_count(), 3);
    assert!(state.reasons().is_some());
}

#[test]
fn the_host_s_saves_stay_out_of_the_deal() {
    let saved = Uuid::new_v4();
    let mut state = State::new();
    let (_, request) = deal_of(&state.update(Action::Open {
        mode: Some(Mode::Suggested),
        filter: CardQueryBuilder::new(),
        deck_count: 3,
        excluded: HashSet::from([saved]),
        from: false,
    }));
    assert_eq!(request.exclude, vec![saved]);
}

#[test]
fn the_next_page_leaves_out_every_card_dealt() {
    let first: Vec<HttpCommanderSuggestion> = (0..PAGE_SIZE)
        .map(|i| suggestion(&format!("Commander {i}")))
        .collect();
    let ids: Vec<Uuid> = first
        .iter()
        .filter_map(|s| s.card.scryfall_data.oracle_id)
        .collect();
    let mut state = suggested(first);
    let mut asked = None;
    for _ in 0..PAGE_SIZE {
        let effects = state.update(Action::Skip);
        if effects
            .iter()
            .any(|e| matches!(e, Effect::DealCommanders { .. }))
        {
            asked = Some(deal_of(&effects));
            break;
        }
    }
    let (ticket, request) = asked.expect("a full page deals more as the pile runs low");
    assert_eq!(request.exclude, ids, "every card dealt so far");
    let _ = state.update(dealt(ticket, vec![suggestion("Talrand")]));
    assert!(names(state.window()).contains(&"Talrand"));
    assert!(state.reasons().is_some());
}

#[test]
fn a_suggested_left_swipe_dismisses_and_undo_lifts_it() {
    let pile = vec![suggestion("Krenko"), suggestion("Narset")];
    let oracle_id = pile[0].card.scryfall_data.oracle_id.unwrap();
    let mut state = suggested(pile);
    assert_eq!(
        state.update(Action::Skip),
        vec![
            Effect::DismissCommander(oracle_id),
            Effect::Confirm(Toast::quick(ToastKind::Info, SKIPPED)),
        ],
        "a short page ended the pile, so nothing more loads"
    );
    assert_eq!(
        state.update(Action::Undo),
        vec![
            Effect::Enter(Direction::Left),
            Effect::UndismissCommander(oracle_id),
            Effect::Confirm(Toast::quick(ToastKind::Info, UNDID_SKIP)),
        ]
    );
}

#[test]
fn a_suggested_reopen_keeps_the_pile_and_its_place() {
    let mut state = suggested(vec![suggestion("Krenko"), suggestion("Narset")]);
    let _ = state.update(Action::Skip);
    assert_eq!(state.update(open_suggested()), Vec::new());
    assert_eq!(names(state.window()), ["Narset"]);
}

#[test]
fn a_failed_first_deal_fails_the_pile() {
    let mut state = State::new();
    let (ticket, _) = deal_of(&state.update(open_suggested()));
    let _ = state.update(Action::Dealt {
        ticket,
        reply: Err(()),
    });
    assert_eq!(state.status(), Status::Failed);
}

#[test]
fn an_empty_deal_says_so_as_a_search_does() {
    let state = suggested(Vec::new());
    assert_eq!(state.status(), Status::Empty);
    assert_eq!(state.message().as_deref(), Some("No commanders to show"));
}

#[test]
fn the_filter_dot_lights_for_a_filter_or_a_sort() {
    let mut filter = CardQueryBuilder::new();
    assert!(!filter_lit(&filter));
    filter.set_sort(CardSortKey::Name);
    assert!(filter_lit(&filter));
    let mut colors = CardQueryBuilder::new();
    colors.set_is_partner(true);
    assert!(filter_lit(&colors));
}

#[test]
fn swiping_the_last_card_says_the_pile_is_spent() {
    let mut state = loaded(&cards(&["Krenko"]));
    let ticket = ticket_of(&state.update(Action::Skip));
    assert_eq!(
        state.status(),
        Status::Loading,
        "the next page is asked for"
    );
    let effects = state.update(Action::Found {
        ticket,
        cards: Vec::new(),
    });
    assert_eq!(state.status(), Status::Empty);
    assert_eq!(
        effects,
        [Effect::Toast(Toast::quick(ToastKind::Info, NO_CARDS_LEFT))]
    );
}

/// A legendary creature named `name` with these keywords and rules text.
fn partner_card(name: &str, keywords: &[&str], text: &str) -> Card {
    let mut card = cards(&[name]).remove(0);
    card.scryfall_data.keywords = Some(keywords.iter().map(|k| (*k).to_owned()).collect());
    card.scryfall_data.oracle_text = Some(text.to_owned());
    card.scryfall_data.type_line = Some("Legendary Creature".to_owned());
    card
}

#[test]
fn tymnas_partner_pile_deals_only_plain_partners() {
    let tymna = partner_card("Tymna the Weaver", &["Partner"], "Partner");
    let mut state = State::new();
    let ticket = ticket_of(&state.update(open(Mode::Partner(Some(Box::new(tymna))))));
    let _found = state.update(Action::Found {
        ticket,
        cards: vec![
            partner_card("Pir, Imaginative Rascal", &["Partner with", "Partner"], "Partner with Toothy, Imaginary Friend (When this creature enters, target player may put Toothy into their hand.)"),
            partner_card("Thrasios, Triton Hero", &["Partner"], "Partner"),
            partner_card("Ian Chesterton", &["Doctor's companion"], "Doctor's companion"),
            partner_card("Kraum, Ludevic's Opus", &["Partner"], "Partner"),
        ],
    });
    assert_eq!(
        names(state.window()),
        ["Thrasios, Triton Hero", "Kraum, Ludevic's Opus"]
    );
}

#[test]
fn the_app_s_commander_swipe_holds_to_the_deck_s_format_legality() {
    let mut builder = CardQueryBuilder::new();
    Mode::Commander(Format::Brawl).apply(&mut builder);
    assert_eq!(
        builder.legalities_contains_all(),
        Some(["brawl".to_owned()].as_slice())
    );
}

/// `Open` for the Commander maybeboard's swipe: Commander's commanders, with the From chip.
fn open_with_from() -> Action {
    Action::Open {
        mode: Some(Mode::Commander(Format::Commander)),
        filter: CardQueryBuilder::new(),
        deck_count: 0,
        excluded: HashSet::new(),
        from: true,
    }
}

/// A commander that leads a Commander deck.
fn legend(name: &str) -> Card {
    let mut card = card(name);
    card.scryfall_data.type_line = Some("Legendary Creature — Elf Druid".to_owned());
    card
}

/// The ticket of the one maybeboard load among `effects`.
fn maybe_load_of(effects: &[Effect]) -> Ticket {
    let loads: Vec<Ticket> = effects
        .iter()
        .filter_map(|e| {
            if let Effect::LoadMaybeboard { ticket } = e {
                Some(*ticket)
            } else {
                None
            }
        })
        .collect();
    let [one] = loads.as_slice() else {
        panic!("one maybeboard load: {effects:?}");
    };
    *one
}

#[test]
fn the_maybeboard_swipe_starts_on_search_and_only_it_has_from() {
    let mut state = State::new();
    let effects = state.update(open_with_from());
    assert_eq!(state.source(), Some(Source::Search));
    let _ = ticket_of(&effects);
    let mut picking = State::new();
    let _ = picking.update(open(Mode::Commander(Format::Commander)));
    assert_eq!(picking.source(), None, "a command-zone pick has no From");
    assert_eq!(
        picking.update(Action::PickSource(Source::Maybeboard)),
        Vec::new()
    );
}

#[test]
fn picking_the_source_already_shown_deals_nothing() {
    let mut state = State::new();
    let _ = state.update(open_with_from());
    assert_eq!(state.update(Action::PickSource(Source::Search)), Vec::new());
    assert_eq!(state.source(), Some(Source::Search));
}

#[test]
fn from_switches_to_the_saved_commanders_matched_for_commander() {
    let mut state = State::new();
    let _ = state.update(open_with_from());
    let ticket = maybe_load_of(&state.update(Action::PickSource(Source::Maybeboard)));
    assert_eq!(state.source(), Some(Source::Maybeboard));
    assert_eq!(state.status(), Status::Loading);
    let effects = state.update(Action::MaybeboardLoaded {
        ticket,
        saved: vec![legend("Meren of Clan Nel Toth"), card("Llanowar Elves")],
    });
    assert!(effects.is_empty(), "{effects:?}");
    assert_eq!(
        names(state.window()),
        ["Meren of Clan Nel Toth"],
        "only commanders"
    );
    assert!(!state.can_save(), "a saved commander can't be saved again");
    let skipped = state.update(Action::Skip);
    assert!(
        !skipped
            .iter()
            .any(|e| matches!(e, Effect::LoadMore { .. } | Effect::DismissCommander(_))),
        "the saved pile is whole and a skip only passes: {skipped:?}"
    );
}

#[test]
fn retrying_the_saved_pile_loads_the_maybeboard_again() {
    let mut state = State::new();
    let _ = state.update(open_with_from());
    let ticket = maybe_load_of(&state.update(Action::PickSource(Source::Maybeboard)));
    let _ = state.update(Action::Failed { ticket });
    assert_eq!(state.load_failure(), Some(maybeboard::LOAD_FAILED));

    let ticket = maybe_load_of(&state.update(Action::Retry));
    assert_eq!(state.load_failure(), None, "the retry is out");
    assert_eq!(state.status(), Status::Loading);
    let _ = state.update(Action::MaybeboardLoaded {
        ticket,
        saved: vec![legend("Meren of Clan Nel Toth")],
    });
    assert_eq!(names(state.window()), ["Meren of Clan Nel Toth"]);
    assert_eq!(state.update(Action::Retry), Vec::new(), "nothing failed");
}

#[test]
fn leaving_a_failed_saved_pile_for_the_search_drops_its_failure() {
    let mut state = State::new();
    let _ = state.update(open_with_from());
    let ticket = maybe_load_of(&state.update(Action::PickSource(Source::Maybeboard)));
    let _ = state.update(Action::Failed { ticket });
    let ticket = ticket_of(&state.update(Action::PickSource(Source::Search)));
    assert_eq!(state.load_failure(), None);
    let _ = state.update(Action::Failed { ticket });
    assert_eq!(state.load_failure(), Some(LOAD_FAILED), "the search's own");
}

#[test]
fn the_saved_pile_says_why_it_is_empty() {
    let mut state = State::new();
    let _ = state.update(open_with_from());
    let ticket = maybe_load_of(&state.update(Action::PickSource(Source::Maybeboard)));
    let _ = state.update(Action::MaybeboardLoaded {
        ticket,
        saved: Vec::new(),
    });
    assert_eq!(state.message().as_deref(), Some(maybeboard::NO_COMMANDERS));
    let ticket = maybe_load_of(&state.update(Action::Refresh(CardQueryBuilder::new())));
    let _ = state.update(Action::MaybeboardLoaded {
        ticket,
        saved: vec![card("Llanowar Elves")],
    });
    assert_eq!(state.message().as_deref(), Some(maybeboard::NO_MATCH));
    let ticket = maybe_load_of(&state.update(Action::Refresh(CardQueryBuilder::new())));
    let _ = state.update(Action::Failed { ticket });
    assert_eq!(state.message().as_deref(), Some(maybeboard::LOAD_FAILED));
    assert_eq!(
        state.status(),
        Status::Empty,
        "the line shows in the card's place"
    );
}

#[test]
fn each_source_keeps_its_own_filter() {
    let mut state = State::new();
    let _ = state.update(open_with_from());
    let mut search_filter = CardQueryBuilder::new();
    search_filter.set_name_contains("meren");
    let _ = state.update(Action::Filter(search_filter.clone()));
    let _ = state.update(Action::PickSource(Source::Maybeboard));
    assert_eq!(
        *state.filter(),
        CardQueryBuilder::new(),
        "Maybe starts unfiltered"
    );
    let back = state.update(Action::PickSource(Source::Search));
    assert_eq!(
        *state.filter(),
        search_filter,
        "Search gets its filter back"
    );
    assert_eq!(state.source(), Some(Source::Search));
    let _ = ticket_of(&back);
}

#[test]
fn every_fresh_open_starts_on_search_with_its_own_filter() {
    let mut state = State::new();
    let _ = state.update(open_with_from());
    let mut search_filter = CardQueryBuilder::new();
    search_filter.set_name_contains("meren");
    let _ = state.update(Action::Filter(search_filter.clone()));
    let ticket = maybe_load_of(&state.update(Action::PickSource(Source::Maybeboard)));
    let _ = state.update(Action::MaybeboardLoaded {
        ticket,
        saved: vec![legend("Meren of Clan Nel Toth")],
    });
    let mut maybe_filter = CardQueryBuilder::new();
    maybe_filter.set_name_contains("krenko");
    let _ = state.update(Action::Filter(maybe_filter.clone()));
    let reopened = state.update(Action::Open {
        mode: Some(Mode::Commander(Format::Commander)),
        filter: maybe_filter.clone(),
        deck_count: 0,
        excluded: HashSet::new(),
        from: true,
    });
    assert_eq!(
        state.source(),
        Some(Source::Search),
        "a fresh open is on Search"
    );
    assert_eq!(*state.filter(), search_filter, "with Search's own filter");
    let _ = ticket_of(&reopened);
    let ticket = maybe_load_of(&state.update(Action::PickSource(Source::Maybeboard)));
    assert_eq!(
        *state.filter(),
        maybe_filter,
        "Maybe's filter is kept for the next switch"
    );
    let _ = ticket;
}

/// A suggested overlay that dealt a full first page and was swiped to its end: the ticket of the
/// next page still out as the last card goes.
fn suggested_swiped_to_the_end(state: &mut State) -> Ticket {
    let first: Vec<HttpCommanderSuggestion> = (0..PAGE_SIZE)
        .map(|i| suggestion(&format!("Commander {i}")))
        .collect();
    *state = suggested(first);
    let mut out = None;
    while state.current().is_some() {
        let effects = state.update(Action::Skip);
        if effects
            .iter()
            .any(|e| matches!(e, Effect::DealCommanders { .. }))
        {
            out = Some(deal_of(&effects).0);
        }
    }
    out.expect("a full page asks for more as it runs low")
}

#[test]
fn a_failed_next_suggested_page_with_no_card_left_shows_failed_and_retry_deals_on() {
    let mut state = State::new();
    let ticket = suggested_swiped_to_the_end(&mut state);
    assert_eq!(state.status(), Status::Loading);
    let _ = state.update(Action::Dealt {
        ticket,
        reply: Err(()),
    });
    assert_eq!(state.status(), Status::Failed, "Couldn't load, not spent");
    let effects = state.update(Action::Retry);
    let (_, request) = deal_of(&effects);
    assert_eq!(
        request.exclude.len(),
        usize::try_from(PAGE_SIZE).unwrap(),
        "the next page after every card swiped, not a fresh deal from the top"
    );
}

#[test]
fn a_failed_suggested_page_then_one_that_lands_ends_empty() {
    let mut state = State::new();
    let ticket = suggested_swiped_to_the_end(&mut state);
    let _ = state.update(Action::Dealt {
        ticket,
        reply: Err(()),
    });
    let (ticket, _) = deal_of(&state.update(Action::Retry));
    let _ = state.update(dealt(ticket, vec![suggestion("Talrand")]));
    assert_eq!(names(state.window()), ["Talrand"]);
    let _ = state.update(Action::Skip);
    assert_eq!(
        state.status(),
        Status::Empty,
        "a page that lands clears the failure"
    );
}

/// A suggestion of a card named `name` that shares a tag with the user's decks.
fn shared(name: &str) -> HttpCommanderSuggestion {
    let mut found = suggestion(name);
    found.reasons.tags = vec![HttpSharedTag {
        slug: "ramp".to_owned(),
        role: None,
    }];
    found
}

/// A full page: `shared_first` commanders that share a tag, then only popular ones, all named
/// with `prefix`.
fn mixed_page(prefix: &str, shared_first: u32) -> Vec<HttpCommanderSuggestion> {
    (0..PAGE_SIZE)
        .map(|i| {
            let name = format!("{prefix} {i}");
            if i < shared_first {
                shared(&name)
            } else {
                suggestion(&name)
            }
        })
        .collect()
}

/// How many of `effects` say the suggestions ran out.
fn spent(effects: &[Effect]) -> usize {
    effects
        .iter()
        .filter(|e| matches!(e, Effect::Toast(t) if t.text == deal::SUGGESTIONS_SPENT))
        .count()
}

/// The deals among `effects`.
fn deals(effects: &[Effect]) -> usize {
    effects
        .iter()
        .filter(|e| matches!(e, Effect::DealCommanders { .. }))
        .count()
}

#[test]
fn the_suggestions_end_is_said_once_when_only_popular_ones_are_left() {
    let mut state = suggested(vec![
        shared("Krenko"),
        suggestion("Atraxa"),
        shared("Narset"),
        suggestion("Kaalia"),
        suggestion("Edgar"),
    ]);
    assert_eq!(
        spent(&state.update(Action::Skip)),
        0,
        "Atraxa is only popular, but Narset is still to come"
    );
    assert_eq!(spent(&state.update(Action::Skip)), 0);
    assert_eq!(
        spent(&state.update(Action::Skip)),
        1,
        "only popular from here"
    );
    let _ = state.update(Action::Undo);
    assert_eq!(spent(&state.update(Action::Skip)), 0, "once per pile");
    assert_eq!(spent(&state.update(Action::Skip)), 0);
}

#[test]
fn one_page_asked_for_early_decides_whether_the_suggestions_ran_out() {
    let mut state = suggested(mixed_page("One", 1));
    let effects = state.update(Action::Skip);
    assert_eq!(spent(&effects), 0, "a page to come may hold one");
    let (ticket, _) = deal_of(&effects);
    assert!(state.current().is_some(), "the swipe never waits for it");
    let effects = state.update(Action::Skip);
    assert_eq!((spent(&effects), deals(&effects)), (0, 0), "asked once");

    // One color mixes them densest: the page holds a suggestion, so the pile goes on.
    let mut page = mixed_page("Two", 0);
    page[5] = shared("Late");
    assert_eq!(spent(&state.update(dealt(ticket, page))), 0);

    let mut state = suggested(mixed_page("One", 1));
    let (ticket, _) = deal_of(&state.update(Action::Skip));
    let landed = state.update(dealt(ticket, mixed_page("Two", 0)));
    assert_eq!(spent(&landed), 1, "that page held none either");
}

#[test]
fn a_failed_early_page_says_nothing_and_never_stops_the_swipe() {
    let mut state = suggested(mixed_page("One", 1));
    let (ticket, _) = deal_of(&state.update(Action::Skip));
    let failed = state.update(Action::Dealt {
        ticket,
        reply: Err(()),
    });
    assert_eq!(spent(&failed), 0);
    assert_eq!(state.status(), Status::Loaded, "the next card is still up");
    let effects = state.update(Action::Skip);
    assert_eq!((spent(&effects), deals(&effects)), (0, 0));
}

#[test]
fn a_user_with_no_decks_or_a_picked_sort_never_hears_the_suggestions_ran_out() {
    let mut state = State::new();
    let opened = state.update(Action::Open {
        mode: Some(Mode::Suggested),
        filter: CardQueryBuilder::new(),
        deck_count: 0,
        excluded: HashSet::new(),
        from: false,
    });
    let (ticket, _) = deal_of(&opened);
    let page = vec![suggestion("Atraxa"), suggestion("Edgar")];
    assert_eq!(spent(&state.update(dealt(ticket, page.clone()))), 0);

    let mut state = suggested(vec![shared("Krenko")]);
    let mut sorted = CardQueryBuilder::new();
    sorted.set_sort(CardSortKey::Name);
    let (ticket, _) = deal_of(&state.update(Action::Filter(sorted)));
    assert_eq!(spent(&state.update(dealt(ticket, page))), 0);
}

#[test]
fn a_filter_or_the_bolt_never_repeats_the_line_and_refresh_deals_a_new_pile() {
    let popular = || vec![suggestion("Atraxa"), suggestion("Edgar")];
    let mut state = State::new();
    let (ticket, _) = deal_of(&state.update(open_suggested()));
    assert_eq!(spent(&state.update(dealt(ticket, popular()))), 1);

    let mut red = CardQueryBuilder::new();
    red.set_color_identity_equals(Colors::from(vec![Color::Red]));
    let (ticket, _) = deal_of(&state.update(Action::Filter(red.clone())));
    assert_eq!(spent(&state.update(dealt(ticket, popular()))), 0);
    for _ in 0..2 {
        let (ticket, _) = deal_of(&state.update(Action::ToggleSuggested));
        assert_eq!(spent(&state.update(dealt(ticket, popular()))), 0);
    }
    let (ticket, _) = deal_of(&state.update(Action::Refresh(red)));
    assert_eq!(spent(&state.update(dealt(ticket, popular()))), 1);
}

#[test]
fn the_bolt_deals_the_same_filter_by_popularity_and_back() {
    let mut state = suggested(vec![shared("Krenko")]);
    assert!(state.suggested_on(), "lit by default");
    let mut red = CardQueryBuilder::new();
    red.set_color_identity_equals(Colors::from(vec![Color::Red]));
    let (_, ranked) = deal_of(&state.update(Action::Filter(red.clone())));
    let ranked = ranked.filter.expect("the filter is sent");
    assert_eq!(ranked.sort(), None, "the suggested order");

    let effects = state.update(Action::ToggleSuggested);
    assert!(!state.suggested_on());
    let popular = deal_of(&effects).1.filter.expect("the filter is sent");
    assert_eq!(popular.sort(), Some(CardSortKey::BestMatch));
    assert_eq!(
        popular.criteria(),
        ranked.criteria(),
        "the same cards, in another order"
    );
    assert_eq!(state.filter(), &red, "the user's own filter shows no sort");

    let mut by_name = red;
    by_name.set_sort(CardSortKey::Name);
    let sorted = deal_of(&state.update(Action::Filter(by_name))).1.filter;
    assert_eq!(
        sorted.and_then(|f| f.sort()),
        Some(CardSortKey::Name),
        "a picked sort leads"
    );
    let (_, back) = deal_of(&state.update(Action::ToggleSuggested));
    assert!(back.filter.is_some());
    assert!(state.suggested_on());
}

#[test]
fn a_first_page_with_no_suggestion_says_so_at_once() {
    let mut state = State::new();
    let (ticket, _) = deal_of(&state.update(open_suggested()));
    let landed = state.update(dealt(ticket, mixed_page("One", 0)));
    assert_eq!((spent(&landed), deals(&landed)), (1, 0));
}

#[test]
fn a_pauper_commander_pile_deals_no_banned_card() {
    let mut drake = card("Crackling Drake");
    drake.scryfall_data.legalities.paupercommander = Some(LegalityKind::NotLegal);
    let mut banned = card("Pradesh Gypsies");
    banned.scryfall_data.legalities.paupercommander = Some(LegalityKind::Banned);
    let mut state = State::new();
    let ticket = ticket_of(&state.update(open(Mode::Commander(Format::PauperCommander))));
    let _found = state.update(Action::Found {
        ticket,
        cards: vec![banned, drake],
    });
    assert_eq!(names(state.window()), ["Crackling Drake"]);
}

#[test]
fn a_next_page_left_while_it_loaded_is_asked_for_again_on_return() {
    let mut state = loaded(&full_page());
    assert!(state.update(Action::Returned).is_empty(), "nothing was out");
    let (lost, query) = search_of(&state.load_more());
    let (ticket, again) = search_of(&state.update(Action::Returned));
    assert_ne!(ticket, lost);
    assert_eq!(again, query);
}

#[test]
fn a_spent_pile_keeps_its_line_on_the_card() {
    let mut state = loaded(&cards(&["Krenko"]));
    assert_eq!(state.end_spans(), Vec::new(), "a card shows");
    let ticket = ticket_of(&state.update(Action::Skip));
    assert_eq!(state.end_spans(), Vec::new(), "a page is out");
    drop(state.update(Action::Found {
        ticket,
        cards: Vec::new(),
    }));
    assert_eq!(state.end_spans(), Source::Search.end_note());
    assert_eq!(state.message(), None, "one line at a time");
    drop(state.update(Action::Undo));
    assert_eq!(names(state.window()), ["Krenko"], "Undo brings it back");
    assert_eq!(state.end_spans(), Vec::new(), "a card shows again");
}

#[test]
fn a_pile_that_dealt_no_card_has_no_end_line() {
    assert_eq!(State::new().end_spans(), Vec::new(), "no mode");
    assert_eq!(loaded(&[]).end_spans(), Vec::new(), "its message says why");
}
