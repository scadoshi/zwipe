use chrono::NaiveDate;

use super::*;
use crate::test_support::card;

fn dsk(digital: bool) -> Box<CatalogSet> {
    Box::new(CatalogSet {
        code: "dsk".to_owned(),
        name: "Duskmourn: House of Horror".to_owned(),
        set_type: "expansion".to_owned(),
        released_at: NaiveDate::from_ymd_opt(2024, 9, 27),
        card_count: 286,
        icon_svg_uri: "https://svgs.scryfall.io/sets/dsk.svg".to_owned(),
        parent_set_code: None,
        digital,
        previewing: false,
    })
}

fn cards(n: usize) -> Vec<Card> {
    (0..n).map(|i| card(&format!("Card {i}"))).collect()
}

fn commander(name: &str) -> Card {
    let mut c = card(name);
    c.scryfall_data.type_line = Some("Legendary Creature — Human".to_owned());
    c
}

/// Opens the page on `dsk` and returns the first page's ticket and query.
fn opened(state: &mut State) -> (Ticket, CardQuery) {
    assert!(matches!(
        state.update(Action::Open("dsk".to_owned()))[..],
        [Effect::EnsureCatalog]
    ));
    let effects = state.update(Action::Set(Some(dsk(false))));
    let [
        Effect::SearchCards {
            ticket,
            code,
            query,
        },
    ] = &effects[..]
    else {
        panic!("one search: {effects:?}");
    };
    assert_eq!(code, "dsk", "held to the set's code");
    (*ticket, (**query).clone())
}

fn full_page() -> usize {
    usize::try_from(PAGE_SIZE).unwrap()
}

#[test]
fn the_first_page_searches_the_set_by_name_in_collector_number_order() {
    let mut state = State::new();
    let (_, query) = opened(&mut state);
    let json = serde_json::to_value(&query).unwrap();
    assert_eq!(
        json["set_equals_any"],
        serde_json::json!(["Duskmourn: House of Horror"])
    );
    assert_eq!(json["order_by"], serde_json::json!("CollectorNumber"));
    assert_eq!(json["offset"], serde_json::json!(0));
    assert_eq!(state.title(), "Duskmourn: House of Horror");
    assert_eq!(state.status(), Status::Loading);
}

#[test]
fn a_digital_set_lets_digital_printings_in() {
    let filter = CardQueryBuilder::new();
    let paper = serde_json::to_value(query_for(&filter, &dsk(false), 0).unwrap()).unwrap();
    let digital = serde_json::to_value(query_for(&filter, &dsk(true), 0).unwrap()).unwrap();
    assert_eq!(paper["digital"], serde_json::json!(false));
    assert!(
        digital
            .get("digital")
            .is_none_or(serde_json::Value::is_null),
        "{digital}"
    );
}

#[test]
fn a_picked_sort_replaces_collector_number_order() {
    let mut filter = CardQueryBuilder::new();
    filter.set_sort(CardSortKey::Name);
    let json = serde_json::to_value(query_for(&filter, &dsk(false), 0).unwrap()).unwrap();
    assert_eq!(json["order_by"], serde_json::json!("Name"));
}

#[test]
fn an_unknown_code_says_so() {
    let mut state = State::new();
    let _ = state.update(Action::Open("zzz".to_owned()));
    assert!(state.update(Action::Set(None)).is_empty());
    assert_eq!(state.status(), Status::Unknown);
    assert_eq!(state.message(), Some(UNKNOWN));
    assert_eq!(state.title(), UNKNOWN_TITLE);
}

#[test]
fn pages_follow_on_until_a_short_one_and_a_late_reply_is_ignored() {
    let mut state = State::new();
    let (ticket, _) = opened(&mut state);
    let _ = state.update(Action::Loaded {
        ticket,
        cards: cards(full_page()),
    });
    assert_eq!(state.status(), Status::Loaded);
    assert!(state.has_more());
    let effects = state.update(Action::LoadMore);
    let [
        Effect::SearchCards {
            ticket: more,
            query,
            ..
        },
    ] = &effects[..]
    else {
        panic!("next page");
    };
    assert_eq!(
        serde_json::to_value(&**query).unwrap()["offset"],
        serde_json::json!(PAGE_SIZE)
    );
    assert!(
        state.update(Action::LoadMore).is_empty(),
        "one page out at a time"
    );
    let _ = state.update(Action::Loaded {
        ticket: *more,
        cards: cards(3),
    });
    assert_eq!(state.cards().len(), full_page() + 3);
    assert_eq!(state.dealt_from(), Some(full_page()));
    assert!(!state.has_more());

    // A filter starts over; the old page's reply lands on nothing.
    let mut filter = CardQueryBuilder::new();
    filter.set_name_contains("zzz");
    let effects = state.update(Action::Filter(Box::new(filter)));
    let [Effect::SearchCards { ticket: fresh, .. }] = &effects[..] else {
        panic!("a fresh search");
    };
    let _ = state.update(Action::Loaded {
        ticket: *more,
        cards: cards(5),
    });
    assert_eq!(state.status(), Status::Loading);
    let _ = state.update(Action::Loaded {
        ticket: *fresh,
        cards: Vec::new(),
    });
    assert_eq!(state.message(), Some(NO_MATCH));
}

#[test]
fn a_failed_first_page_retries() {
    let mut state = State::new();
    let (ticket, _) = opened(&mut state);
    let _ = state.update(Action::Failed { ticket });
    assert_eq!(state.message(), Some(LOAD_FAILED));
    assert!(matches!(
        state.update(Action::Retry)[..],
        [Effect::SearchCards { .. }]
    ));
}

#[test]
fn a_failed_next_page_says_so_and_retries_from_where_it_stopped() {
    let mut state = State::new();
    let (ticket, _) = opened(&mut state);
    let _ = state.update(Action::Loaded {
        ticket,
        cards: cards(full_page()),
    });
    let [Effect::SearchCards { ticket: more, .. }] = state.update(Action::LoadMore)[..] else {
        panic!("next page");
    };
    let _ = state.update(Action::Failed { ticket: more });
    assert!(state.page_failed());
    assert!(!state.has_more(), "no paging past a failure");
    assert_eq!(state.status(), Status::Loaded, "the cards stay");
    assert!(
        state.update(Action::LoadMore).is_empty(),
        "only Retry asks again"
    );
    pick_first(&mut state);
    for _ in 0..full_page() {
        let _ = state.update(Action::Next);
    }
    assert_eq!(state.pile(), Pile::Failed);
    let effects = state.update(Action::Retry);
    let [Effect::SearchCards { query, .. }] = &effects[..] else {
        panic!("the failed page again");
    };
    assert_eq!(
        serde_json::to_value(&**query).unwrap()["offset"],
        serde_json::json!(PAGE_SIZE)
    );
    assert!(!state.page_failed());
}

#[test]
fn a_grid_tap_opens_swipe_mode_on_that_card_with_the_cards_before_it_a_step_back() {
    let mut state = State::new();
    let (ticket, _) = opened(&mut state);
    let page = cards(3);
    let (first, picked, last) = (
        page[0].scryfall_data.id,
        page[1].scryfall_data.id,
        page[2].scryfall_data.id,
    );
    let _ = state.update(Action::Loaded {
        ticket,
        cards: page,
    });
    assert!(
        state.seen().is_none(),
        "no swipe yet, so no card to come back to"
    );
    assert!(matches!(
        state.update(Action::Pick(picked))[..],
        [Effect::Navigate(Destination::Swipe)]
    ));
    assert_eq!(state.current().map(|c| c.scryfall_data.id), Some(picked));
    assert_eq!(state.seen().map(|c| c.scryfall_data.id), Some(picked));
    assert!(matches!(
        state.update(Action::BackOne)[..],
        [Effect::Enter(Direction::Left)]
    ));
    assert_eq!(state.current().map(|c| c.scryfall_data.id), Some(first));
    assert!(
        !state.can_back_one(),
        "the set's first card has nothing behind it"
    );
    assert!(
        state.update(Action::BackOne).is_empty(),
        "nothing to step back to"
    );
    for _ in 0..3 {
        let _ = state.update(Action::Next);
    }
    assert_eq!(state.pile(), Pile::End);
    assert_eq!(
        state.seen().map(|c| c.scryfall_data.id),
        Some(last),
        "past the end the grid comes back to the last card"
    );
    assert!(
        state.update(Action::Pick(Uuid::nil())).is_empty(),
        "a card the set doesn't hold"
    );
    let _ = state.update(Action::Filter(Box::default()));
    assert!(
        state.seen().is_none(),
        "a new search starts the cursor afresh"
    );
}

/// Opens swipe mode on the page's first card, as a tap on it does.
fn pick_first(state: &mut State) {
    let first = state.cards().first().map(|c| c.scryfall_data.id).unwrap();
    let _ = state.update(Action::Pick(first));
}

#[test]
fn swipe_mode_on_the_first_card_steps_both_ways() {
    let mut state = State::new();
    let (ticket, _) = opened(&mut state);
    let page = cards(3);
    let first = page[0].scryfall_data.id;
    let _ = state.update(Action::Loaded {
        ticket,
        cards: page,
    });
    pick_first(&mut state);
    assert_eq!(state.current().map(|c| c.scryfall_data.id), Some(first));
    assert!(
        !state.can_back_one(),
        "the first card has nothing behind it"
    );
    assert!(
        state.update(Action::BackOne).is_empty(),
        "nothing to step back to"
    );
    let _ = state.update(Action::Next);
    assert_eq!(
        state.current().map(|c| c.scryfall_data.name.as_str()),
        Some("Card 1")
    );
    assert!(matches!(
        state.update(Action::BackOne)[..],
        [Effect::Enter(Direction::Left)]
    ));
    assert_eq!(state.current().map(|c| c.scryfall_data.id), Some(first));
    for _ in 0..3 {
        let _ = state.update(Action::Next);
    }
    assert_eq!(state.pile(), Pile::End);
    assert!(state.can_back_one(), "past the last card");
}

#[test]
fn a_set_with_no_cards_has_nothing_to_step_back_to() {
    let mut state = State::new();
    let (ticket, _) = opened(&mut state);
    let _ = state.update(Action::Loaded {
        ticket,
        cards: Vec::new(),
    });
    assert_eq!(state.pile(), Pile::Empty);
    assert!(!state.can_back_one());
}

#[test]
fn send_to_asks_a_signed_out_visitor_to_log_in() {
    let mut state = State::new();
    let (ticket, _) = opened(&mut state);
    let _ = state.update(Action::Loaded {
        ticket,
        cards: vec![commander("Edgar Markov")],
    });
    pick_first(&mut state);
    assert!(matches!(
        state.update(Action::SendTo { signed_in: false })[..],
        [Effect::Navigate(Destination::Login)]
    ));
    assert!(matches!(
        state.update(Action::SendTo { signed_in: true })[..],
        [Effect::OpenSendTo(_)]
    ));
}

#[test]
fn the_same_code_again_keeps_the_page() {
    let mut state = State::new();
    let (ticket, _) = opened(&mut state);
    let _ = state.update(Action::Loaded {
        ticket,
        cards: cards(2),
    });
    assert!(state.update(Action::Open("DSK".to_owned())).is_empty());
    assert_eq!(state.cards().len(), 2);
}

#[test]
fn the_lookup_waits_for_the_catalog_then_names_the_set() {
    let mut state = State::new();
    let _ = state.update(Action::Open("DSK".to_owned()));
    let mut catalog = Catalog::default();
    assert_eq!(state.lookup(&catalog), None, "still loading");
    catalog
        .set_catalog
        .settle(Some(vec![*dsk(false)]), chrono::Utc::now());
    assert_eq!(state.lookup(&catalog), Some(Action::Set(Some(dsk(false)))));
    let _ = state.update(Action::Set(Some(dsk(false))));
    assert_eq!(state.lookup(&catalog), None, "already named");
}

#[test]
fn a_reload_resumes_swipe_mode_on_the_address_s_card_once_it_loads() {
    let mut state = State::new();
    let (ticket, _) = opened(&mut state);
    let page = cards(3);
    let (first, held) = (page[0].scryfall_data.id, page[2].scryfall_data.id);
    assert!(
        state.update(Action::Resume(held)).is_empty(),
        "waits on the page"
    );
    let _ = state.update(Action::Loaded {
        ticket,
        cards: page,
    });
    assert_eq!(state.current().map(|c| c.scryfall_data.id), Some(held));
    assert_eq!(state.seen().map(|c| c.scryfall_data.id), Some(held));
    let _ = state.update(Action::BackOne);
    let _ = state.update(Action::BackOne);
    assert_eq!(
        state.current().map(|c| c.scryfall_data.id),
        Some(first),
        "the cards before it a step back"
    );
    assert!(
        state.update(Action::Resume(first)).is_empty(),
        "the card on screen already: nothing moves"
    );
}

#[test]
fn a_link_s_card_asked_for_before_the_catalog_names_the_set_still_resumes() {
    let mut state = State::new();
    let _ = state.update(Action::Open("dsk".to_owned()));
    let page = cards(3);
    let held = page[2].scryfall_data.id;
    assert!(
        state.update(Action::Resume(held)).is_empty(),
        "nothing to search yet"
    );
    let effects = state.update(Action::Set(Some(dsk(false))));
    let [Effect::SearchCards { ticket, .. }] = &effects[..] else {
        panic!("one search: {effects:?}");
    };
    let _ = state.update(Action::Loaded {
        ticket: *ticket,
        cards: page,
    });
    assert_eq!(state.current().map(|c| c.scryfall_data.id), Some(held));
}

#[test]
fn a_card_past_the_first_page_pages_on_until_it_comes() {
    let mut state = State::new();
    let (ticket, _) = opened(&mut state);
    let full = usize::try_from(PAGE_SIZE).unwrap();
    let _ = state.update(Action::Loaded {
        ticket,
        cards: cards(full),
    });
    let later = card("Later");
    let id = later.scryfall_data.id;
    let effects = state.update(Action::Resume(id));
    let [Effect::SearchCards { ticket, .. }] = effects[..] else {
        panic!("asks for the next page: {effects:?}");
    };
    let _ = state.update(Action::Loaded {
        ticket,
        cards: vec![later],
    });
    assert_eq!(state.current().map(|c| c.scryfall_data.id), Some(id));
}

#[test]
fn a_card_the_set_does_not_hold_leaves_swipe_mode_on_its_first() {
    let mut state = State::new();
    let (ticket, _) = opened(&mut state);
    let page = cards(2);
    let first = page[0].scryfall_data.id;
    let _ = state.update(Action::Resume(card("Elsewhere").scryfall_data.id));
    let effects = state.update(Action::Loaded {
        ticket,
        cards: page,
    });
    assert!(effects.is_empty(), "a short page ends the set: {effects:?}");
    assert_eq!(state.current().map(|c| c.scryfall_data.id), Some(first));
}

#[test]
fn a_filter_s_every_page_in_counts_what_it_leaves_of_the_set() {
    let mut state = State::new();
    let (ticket, _) = opened(&mut state);
    let _ = state.update(Action::Loaded {
        ticket,
        cards: cards(3),
    });
    assert_eq!(state.facts().unwrap().count, "286 cards", "no filter");
    let mut filter = CardQueryBuilder::new();
    filter.set_name_contains("jace");
    let effects = state.update(Action::Filter(Box::new(filter)));
    let [Effect::SearchCards { ticket, .. }] = &effects[..] else {
        panic!("a fresh search");
    };
    let _ = state.update(Action::Loaded {
        ticket: *ticket,
        cards: cards(1),
    });
    assert_eq!(state.facts().unwrap().count, "1 of 286 cards");
}

#[test]
fn one_retry_waits_for_the_set_list_it_asked_for() {
    let now = chrono::Utc::now();
    let mut state = State::new();
    let _ = state.update(Action::Open("dsk".to_owned()));
    let mut catalog = Catalog::default();
    assert!(catalog.set_catalog.claim(now));
    catalog.set_catalog.settle(None, now);
    let failed = state.lookup(&catalog).unwrap();
    let _ = state.update(failed);
    assert_eq!(state.status(), Status::Failed);

    let _ = state.update(Action::Retry);
    assert!(catalog.set_catalog.claim(now), "the Retry's fetch is out");
    assert_eq!(state.lookup(&catalog), None, "not the last failure");
    catalog.set_catalog.settle(Some(vec![*dsk(false)]), now);
    let found = state.lookup(&catalog).unwrap();
    let _ = state.update(found);
    assert!(state.set().is_some(), "the first Retry names the set");
}

#[test]
fn a_set_page_is_unnamed_only_until_the_catalog_answers() {
    let waiting = || {
        let mut state = State::new();
        let _ = state.update(Action::Open("dsk".to_owned()));
        state
    };
    assert!(waiting().is_unnamed(), "a shape, not the code");

    let mut named = State::new();
    let _ = opened(&mut named);
    assert_eq!(named.status(), Status::Loading, "its cards are still out");
    assert!(!named.is_unnamed());

    let mut unknown = waiting();
    let _ = unknown.update(Action::Set(None));
    assert!(!unknown.is_unnamed(), "Set not found is its title");

    let mut failed = waiting();
    let _ = failed.update(Action::CatalogFailed);
    assert!(
        !failed.is_unnamed(),
        "the code names a page that can't load"
    );
    let _ = failed.update(Action::Retry);
    assert!(failed.is_unnamed());
}

#[test]
fn swipe_mode_offers_retry_when_its_first_load_fails() {
    let mut state = State::new();
    let _ = state.update(Action::Open("dsk".to_owned()));
    let _ = state.update(Action::CatalogFailed);
    assert_eq!(state.pile(), Pile::Failed, "the list of sets didn't load");
    assert_eq!(state.pile_failed(), LOAD_FAILED);
    assert!(matches!(
        state.update(Action::Retry)[..],
        [Effect::EnsureCatalog]
    ));
    assert_eq!(state.pile(), Pile::Loading);

    let mut state = State::new();
    let (ticket, _) = opened(&mut state);
    let _ = state.update(Action::Failed { ticket });
    assert_eq!(state.pile(), Pile::Failed, "the set's cards didn't load");
    assert_eq!(state.pile_failed(), LOAD_FAILED);
}

#[test]
fn swipe_mode_says_the_rest_failed_past_the_cards_it_has() {
    let mut state = State::new();
    let (ticket, _) = opened(&mut state);
    let _ = state.update(Action::Loaded {
        ticket,
        cards: cards(full_page()),
    });
    let [Effect::SearchCards { ticket, .. }] = state.update(Action::LoadMore)[..] else {
        panic!("next page");
    };
    let _ = state.update(Action::Failed { ticket });
    assert_eq!(state.pile_failed(), MORE_FAILED);
}

#[test]
fn a_page_left_while_it_loaded_asks_again_on_return() {
    let mut state = State::new();
    let (lost, _) = opened(&mut state);
    let effects = state.update(Action::Returned);
    let [Effect::SearchCards { ticket, .. }] = &effects[..] else {
        panic!("asks again: {effects:?}")
    };
    let ticket = *ticket;
    assert_ne!(ticket, lost);
    let _ = state.update(Action::Loaded {
        ticket,
        cards: cards(2),
    });
    assert_eq!(state.status(), Status::Loaded);
    assert!(state.update(Action::Returned).is_empty(), "nothing was out");
}

#[test]
fn a_later_page_left_while_it_loaded_asks_for_the_same_cards_on_return() {
    let mut state = State::new();
    let (first, _) = opened(&mut state);
    let _ = state.update(Action::Loaded {
        ticket: first,
        cards: cards(usize::try_from(PAGE_SIZE).unwrap()),
    });
    let effects = state.update(Action::LoadMore);
    let [Effect::SearchCards { query: lost, .. }] = &effects[..] else {
        panic!("asks for the next page: {effects:?}")
    };
    let effects = state.update(Action::Returned);
    let [Effect::SearchCards { query, .. }] = &effects[..] else {
        panic!("asks again: {effects:?}")
    };
    assert_eq!(query, lost);
    assert_eq!(state.status(), Status::Loaded, "the cards it had stay");
}
