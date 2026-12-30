use zwipe_core::domain::card::{Card, slug};

use super::*;
use crate::test_support::card;

fn cards(names: &[&str]) -> Vec<Card> {
    names.iter().map(|name| card(name)).collect()
}

/// Loads `query`, returning the lookup's ticket and what it asks for.
fn loading(state: &mut State, query: &str) -> (Ticket, HttpCardLookup) {
    let effects = state.update(Action::Load(query.to_owned()));
    let [Effect::Lookup { ticket, lookup }] = effects.as_slice() else {
        panic!("a load looks the text up: {effects:?}");
    };
    (*ticket, lookup.clone())
}

fn card_page(name: &str) -> Destination {
    Destination::Card(slug::card_slug(name).unwrap())
}

#[test]
fn a_load_looks_up_the_trimmed_text_and_shows_loading() {
    let mut state = State::new();
    let (_, lookup) = loading(&mut state, "  solemn ");
    assert_eq!(lookup.name().as_str(), "solemn");
    assert_eq!(state.query(), "solemn");
    assert_eq!(state.status(), Status::Loading);
    assert_eq!(state.summary(), "Cards matching “solemn”");
}

#[test]
fn several_matches_show_in_order() {
    let mut state = State::new();
    let (ticket, _) = loading(&mut state, "solemn");
    let effects = state.update(Action::Loaded {
        ticket,
        cards: cards(&["Solemn Simulacrum", "Solemn Offering"]),
    });
    assert_eq!(effects, []);
    assert_eq!(state.status(), Status::Several);
    let names: Vec<&str> = state
        .cards()
        .iter()
        .map(|c| c.scryfall_data.name.as_str())
        .collect();
    assert_eq!(names, ["Solemn Simulacrum", "Solemn Offering"]);
}

#[test]
fn one_match_opens_its_card_in_place_of_the_page() {
    let mut state = State::new();
    let (ticket, _) = loading(&mut state, "simulacrum");
    let effects = state.update(Action::Loaded {
        ticket,
        cards: cards(&["Solemn Simulacrum"]),
    });
    assert_eq!(effects, [Effect::Replace(card_page("Solemn Simulacrum"))]);
}

#[test]
fn no_match_says_so() {
    let mut state = State::new();
    let (ticket, _) = loading(&mut state, "zzqx");
    let _ = state.update(Action::Loaded {
        ticket,
        cards: Vec::new(),
    });
    assert_eq!(state.status(), Status::NoMatch);
    assert_eq!(state.cards().len(), 0);
}

#[test]
fn text_no_card_could_have_matches_nothing_without_asking() {
    let mut state = State::new();
    assert_eq!(state.update(Action::Load(" ?! ".to_owned())), []);
    assert_eq!(state.status(), Status::NoMatch);
}

#[test]
fn no_text_asks_for_one_without_asking_the_server() {
    let mut state = State::new();
    assert_eq!(state.update(Action::Load("  ".to_owned())), []);
    assert_eq!(state.status(), Status::NoQuery);
    assert_eq!(state.title(), NO_QUERY_TITLE);
    assert_eq!(state.message(), Some(NO_QUERY));
}

#[test]
fn a_stale_answer_is_dropped() {
    let mut state = State::new();
    let (old, _) = loading(&mut state, "solemn");
    let (new, _) = loading(&mut state, "goblin");
    let _ = state.update(Action::Loaded {
        ticket: old,
        cards: cards(&["Solemn Simulacrum", "Solemn Offering"]),
    });
    assert_eq!(state.status(), Status::Loading, "the old answer is dropped");
    let _ = state.update(Action::Loaded {
        ticket: new,
        cards: cards(&["Goblin Guide", "Goblin Bombardment"]),
    });
    assert_eq!(state.cards().len(), 2);
    assert_eq!(state.query(), "goblin");
}

#[test]
fn a_failure_offers_retry_which_asks_again() {
    let mut state = State::new();
    let (ticket, _) = loading(&mut state, "solemn");
    let _ = state.update(Action::Failed {
        ticket,
        failure: Failure::Other,
    });
    assert_eq!(state.status(), Status::Failed);
    let effects = state.update(Action::Retry);
    assert!(
        matches!(effects.as_slice(), [Effect::Lookup { lookup, .. }] if lookup.name().as_str() == "solemn"),
        "{effects:?}"
    );
    assert_eq!(state.status(), Status::Loading);
}

#[test]
fn rate_limited_says_so_and_retry_asks_again() {
    let mut state = State::new();
    let (ticket, _) = loading(&mut state, "solemn");
    let _ = state.update(Action::Failed {
        ticket,
        failure: Failure::RateLimited { retry_after: None },
    });
    assert_eq!(state.status(), Status::RateLimited);
    assert_eq!(state.update(Action::Retry).len(), 1);
}

#[test]
fn retry_does_nothing_unless_a_lookup_failed() {
    let mut state = State::new();
    let _ = loading(&mut state, "solemn");
    assert_eq!(state.update(Action::Retry), []);
}

#[test]
fn a_pick_opens_swipe_on_that_card_and_the_grid_finds_the_last_card_seen() {
    let mut state = State::new();
    let (ticket, _) = loading(&mut state, "solemn");
    let found = cards(&["Solemn Simulacrum", "Solemn Offering", "Solemn Recruit"]);
    let picked = found[1].scryfall_data.id;
    let _ = state.update(Action::Loaded {
        ticket,
        cards: found,
    });
    assert_eq!(state.seen(), None, "nothing seen before a pick");
    assert_eq!(state.update(Action::Pick(picked)), [Effect::OpenSwipe]);
    let name = |state: &State| state.current().map(|c| c.scryfall_data.name.clone());
    assert_eq!(name(&state).as_deref(), Some("Solemn Offering"));

    let _ = state.update(Action::Next);
    assert_eq!(name(&state).as_deref(), Some("Solemn Recruit"));
    let _ = state.update(Action::Next);
    assert_eq!(state.pile(), Pile::End);
    assert_eq!(
        state.seen().map(|c| c.scryfall_data.name.as_str()),
        Some("Solemn Recruit"),
        "past the end, the grid's cursor lands on the last card"
    );
    assert!(matches!(
        state.update(Action::BackOne).as_slice(),
        [Effect::Enter(_)]
    ));
    assert_eq!(name(&state).as_deref(), Some("Solemn Recruit"));
    let _ = state.update(Action::BackOne);
    let _ = state.update(Action::BackOne);
    assert!(
        !state.can_back_one(),
        "the first card has nothing behind it"
    );
    assert_eq!(state.update(Action::BackOne), []);
    assert_eq!(
        state.update(Action::SendTo { signed_in: false }),
        [Effect::LogIn]
    );
    assert!(matches!(
        state.update(Action::SendTo { signed_in: true }).as_slice(),
        [Effect::OpenSendTo(card)] if card.scryfall_data.name == "Solemn Simulacrum"
    ));
}

#[test]
fn a_swipe_link_resumes_on_its_card_paging_on_until_a_page_holds_it() {
    let mut state = State::new();
    let (ticket, _) = loading(&mut state, "goblin");
    let names: Vec<String> = (0..LOOKUP_PAGE).map(|i| format!("Goblin {i}")).collect();
    let first = cards(&names.iter().map(String::as_str).collect::<Vec<_>>());
    let later = cards(&["Goblin Late", "Goblin Last"]);
    let wanted = later[0].scryfall_data.id;
    assert_eq!(state.update(Action::ResumeSwipe(wanted)), []);
    let asked = state.update(Action::Loaded {
        ticket,
        cards: first,
    });
    let [Effect::Lookup { ticket: more, .. }] = asked.as_slice() else {
        panic!("the first page lacks it, so the next is asked for: {asked:?}");
    };
    assert!(state.resuming());
    let _ = state.update(Action::Loaded {
        ticket: *more,
        cards: later,
    });
    assert!(!state.resuming());
    assert_eq!(state.current().map(|c| c.scryfall_data.id), Some(wanted));
}

/// `n` cards named `prefix` 1 to `n`.
fn many(prefix: &str, n: usize) -> Vec<Card> {
    (1..=n).map(|i| card(&format!("{prefix} {i}"))).collect()
}

/// A page showing a full first page of results for "a".
fn first_page() -> State {
    let mut state = State::new();
    let (ticket, _) = loading(&mut state, "a");
    let _ = state.update(Action::Loaded {
        ticket,
        cards: many("First", 20),
    });
    state
}

#[test]
fn the_page_asks_for_the_first_page_of_twenty() {
    let mut state = State::new();
    let (_, lookup) = loading(&mut state, "a");
    assert_eq!(lookup.offset(), Some(0), "a paged lookup, so pages of 20");
    assert!(
        first_page().has_more(),
        "a full page may have more behind it"
    );
}

#[test]
fn load_more_asks_for_the_next_page_once_and_it_joins_the_list() {
    let mut state = first_page();
    let effects = state.update(Action::LoadMore);
    let [Effect::Lookup { ticket, lookup }] = effects.as_slice() else {
        panic!("one lookup: {effects:?}");
    };
    assert_eq!(lookup.offset(), Some(20));
    assert_eq!(
        state.update(Action::LoadMore),
        [],
        "one next page at a time"
    );
    let _ = state.update(Action::Loaded {
        ticket: *ticket,
        cards: many("Second", 20),
    });
    assert_eq!(state.cards().len(), 40);
    assert_eq!(state.status(), Status::Several);
    let effects = state.update(Action::LoadMore);
    let [Effect::Lookup { lookup, .. }] = effects.as_slice() else {
        panic!("one lookup: {effects:?}");
    };
    assert_eq!(lookup.offset(), Some(40));
}

#[test]
fn a_short_page_is_the_last() {
    let mut state = first_page();
    let effects = state.update(Action::LoadMore);
    let [Effect::Lookup { ticket, .. }] = effects.as_slice() else {
        panic!("one lookup: {effects:?}");
    };
    let _ = state.update(Action::Loaded {
        ticket: *ticket,
        cards: many("Last", 7),
    });
    assert_eq!(state.cards().len(), 27);
    assert!(!state.has_more());
    assert_eq!(state.update(Action::LoadMore), []);
}

#[test]
fn a_failed_next_page_keeps_the_list_and_the_next_scroll_asks_again() {
    let mut state = first_page();
    let effects = state.update(Action::LoadMore);
    let [Effect::Lookup { ticket, .. }] = effects.as_slice() else {
        panic!("one lookup: {effects:?}");
    };
    let _ = state.update(Action::Failed {
        ticket: *ticket,
        failure: Failure::Other,
    });
    assert_eq!(state.status(), Status::Several);
    assert_eq!(state.cards().len(), 20);
    assert_eq!(state.update(Action::LoadMore).len(), 1, "asks again");
}

#[test]
fn a_new_text_drops_a_next_page_still_out() {
    let mut state = first_page();
    let effects = state.update(Action::LoadMore);
    let [Effect::Lookup { ticket: old, .. }] = effects.as_slice() else {
        panic!("one lookup: {effects:?}");
    };
    let (_, _) = loading(&mut state, "b");
    let _ = state.update(Action::Loaded {
        ticket: *old,
        cards: many("Stale", 20),
    });
    assert_eq!(state.status(), Status::Loading);
    assert_eq!(state.cards().len(), 0);
}

#[test]
fn a_next_page_says_where_its_cards_start_so_they_deal_in() {
    let mut state = first_page();
    assert_eq!(
        state.dealt_from(),
        None,
        "the first page keeps its own entrance"
    );
    let effects = state.update(Action::LoadMore);
    let [Effect::Lookup { ticket, .. }] = effects.as_slice() else {
        panic!("one lookup: {effects:?}");
    };
    let _ = state.update(Action::Loaded {
        ticket: *ticket,
        cards: many("Second", 20),
    });
    assert_eq!(state.dealt_from(), Some(20));
    let (_, _) = loading(&mut state, "b");
    assert_eq!(state.dealt_from(), None, "a new text starts over");
}

#[test]
fn a_page_of_results_keeps_its_loaded_pages_and_resumes_on_them() {
    let mut state = first_page();
    let effects = state.update(Action::LoadMore);
    let [Effect::Lookup { ticket, .. }] = effects.as_slice() else {
        panic!("one lookup: {effects:?}");
    };
    let _ = state.update(Action::Loaded {
        ticket: *ticket,
        cards: many("Second", 20),
    });
    let kept = state.kept().expect("results to keep");
    assert_eq!(kept.query(), "a");

    let mut back = State::new();
    assert_eq!(back.update(Action::Resume(kept)), [], "nothing to look up");
    assert_eq!(back.status(), Status::Several);
    assert_eq!(back.cards().len(), 40);
    assert_eq!(back.query(), "a");
    let effects = back.update(Action::LoadMore);
    let [Effect::Lookup { lookup, .. }] = effects.as_slice() else {
        panic!("one lookup: {effects:?}");
    };
    assert_eq!(
        lookup.offset(),
        Some(40),
        "the next page after what it kept"
    );
}

#[test]
fn resumed_results_do_not_deal_in_again() {
    let mut state = first_page();
    let effects = state.update(Action::LoadMore);
    let [Effect::Lookup { ticket, .. }] = effects.as_slice() else {
        panic!("one lookup: {effects:?}");
    };
    let _ = state.update(Action::Loaded {
        ticket: *ticket,
        cards: many("Second", 20),
    });
    let kept = state.kept().expect("results to keep");
    assert_eq!(state.dealt_from(), Some(20));
    let _ = state.update(Action::Resume(kept));
    assert_eq!(
        state.dealt_from(),
        None,
        "Back shows the kept cards in place"
    );
}

#[test]
fn only_shown_results_are_kept() {
    let mut state = State::new();
    assert!(state.kept().is_none(), "nothing loaded");
    let _ = loading(&mut state, "a");
    assert!(state.kept().is_none(), "still loading");
}

#[test]
fn spent_results_resume_spent() {
    let mut state = State::new();
    let (ticket, _) = loading(&mut state, "a");
    let _ = state.update(Action::Loaded {
        ticket,
        cards: many("Only", 7),
    });
    let mut back = State::new();
    let _ = back.update(Action::Resume(state.kept().unwrap()));
    assert!(!back.has_more());
    assert_eq!(back.update(Action::LoadMore), []);
}

#[test]
fn swipe_mode_offers_retry_when_its_first_lookup_fails() {
    for (failure, line) in [
        (Failure::Other, FAILED),
        (Failure::RateLimited { retry_after: None }, RATE_LIMITED),
    ] {
        let mut state = State::new();
        let (ticket, _) = loading(&mut state, "goblin");
        let _ = state.update(Action::Failed { ticket, failure });
        assert_eq!(state.pile(), Pile::Failed, "{line}");
        assert_eq!(state.pile_failed(), line);
        assert!(matches!(
            state.update(Action::Retry)[..],
            [Effect::Lookup { .. }]
        ));
        assert_eq!(state.pile(), Pile::Loading, "{line}");
    }
}

#[test]
fn a_failed_next_page_says_so_until_retry_brings_its_cards() {
    let mut state = first_page();
    assert!(!state.page_failed(), "nothing failed yet");
    let effects = state.update(Action::LoadMore);
    let [Effect::Lookup { ticket, .. }] = effects.as_slice() else {
        panic!("one lookup: {effects:?}");
    };
    let _ = state.update(Action::Failed {
        ticket: *ticket,
        failure: Failure::Other,
    });
    assert!(state.page_failed());

    let effects = state.update(Action::Retry);
    let [Effect::Lookup { ticket, lookup }] = effects.as_slice() else {
        panic!("Retry asks again: {effects:?}");
    };
    assert_eq!(lookup.offset(), Some(20), "the page that failed");
    assert!(!state.page_failed(), "the retry is out");
    let _ = state.update(Action::Loaded {
        ticket: *ticket,
        cards: many("Second", 20),
    });
    assert!(!state.page_failed());
    assert_eq!(state.cards().len(), 40);
}

/// `state` left and come back to in swipe mode, as the app does it.
fn left_and_back(state: &State) -> State {
    let kept = state.kept().expect("results to keep");
    let on_screen = kept.on_screen().expect("a card on screen");
    let mut back = State::new();
    assert_eq!(back.update(Action::Resume(kept)), []);
    assert_eq!(back.update(Action::ResumeSwipe(on_screen)), []);
    back
}

#[test]
fn kept_results_resume_swipe_mode_on_the_card_it_was_on() {
    let on = |state: &State| state.current().map(|c| c.scryfall_data.name.clone());
    let mut state = first_page();
    let twelfth = state.cards()[11].scryfall_data.id;
    let _ = state.update(Action::Pick(twelfth));
    let mut back = left_and_back(&state);
    assert_eq!(on(&back).as_deref(), Some("First 12"));
    assert!(back.can_back_one(), "the cards before it are a step back");

    let _ = back.update(Action::Next);
    assert_eq!(on(&left_and_back(&back)).as_deref(), Some("First 13"));
}

#[test]
fn kept_results_resume_after_a_first_card_came_back_and_moved_on() {
    let on = |state: &State| state.current().map(|c| c.scryfall_data.name.clone());
    let mut state = first_page();
    let first = state.cards()[0].scryfall_data.id;
    let _ = state.update(Action::Pick(first));
    let mut back = left_and_back(&state);
    assert_eq!(on(&back).as_deref(), Some("First 1"));
    let _ = back.update(Action::Next);
    assert_eq!(on(&left_and_back(&back)).as_deref(), Some("First 2"));
}

#[test]
fn kept_results_past_the_end_resume_swipe_mode_on_the_last_card() {
    let mut state = State::new();
    let (ticket, _) = loading(&mut state, "a");
    let _ = state.update(Action::Loaded {
        ticket,
        cards: many("Only", 2),
    });
    let last = state.cards()[1].scryfall_data.id;
    let _ = state.update(Action::Pick(last));
    let _ = state.update(Action::Next);
    assert_eq!(state.pile(), Pile::End);
    let back = left_and_back(&state);
    assert_eq!(back.current().map(|c| c.scryfall_data.id), Some(last));
}
