use chrono::Duration as ChronoDuration;
use zwipe_core::domain::deck::Format;
use zwipe_core::domain::deck::deck_metrics::DeckMetrics;
use zwipe_core::http::helpers::Patch;

use super::*;
use crate::test_support::{card, deck, deck_profile};
use crate::toast::NORMAL;

fn typed(name: &str, type_line: &str) -> Card {
    let mut c = card(name);
    c.scryfall_data.type_line = Some(type_line.to_owned());
    c
}

fn id(card: &Card) -> Uuid {
    card.scryfall_data.id
}

fn blank() -> CardQueryBuilder {
    CardQueryBuilder::default()
}

fn toasts(effects: &[Effect]) -> Vec<(ToastKind, String)> {
    effects
        .iter()
        .filter_map(|e| {
            if let Effect::Toast(t) = e {
                Some((t.kind, t.text.clone()))
            } else {
                None
            }
        })
        .collect()
}

fn undo_records(effects: &[Effect]) -> Vec<UndoAction> {
    effects
        .iter()
        .filter_map(|e| {
            if let Effect::RecordUndo(a) = e {
                Some((**a).clone())
            } else {
                None
            }
        })
        .collect()
}

fn debounce(effects: &[Effect]) -> Ticket {
    effects
        .iter()
        .find_map(|e| {
            if let Effect::Debounce { ticket, .. } = e {
                Some(*ticket)
            } else {
                None
            }
        })
        .expect("a debounce")
}

/// A state whose load is out, with the deck and tokens tickets.
fn loading(filter: CardQueryBuilder) -> (State, Uuid, Ticket, Ticket) {
    let deck_id = Uuid::new_v4();
    let mut state = State::new();
    let effects = state.update(Action::Load {
        deck_id,
        filter: Box::new(filter),
    });
    let [
        Effect::FetchDeck {
            ticket: deck_ticket,
            deck_id: d1,
        },
        Effect::FetchTokens {
            ticket: tokens_ticket,
            deck_id: d2,
        },
    ] = effects.as_slice()
    else {
        panic!("Load fetches the deck and tokens: {effects:?}");
    };
    assert_eq!((*d1, *d2), (deck_id, deck_id));
    (state, deck_id, *deck_ticket, *tokens_ticket)
}

/// Sol Ring and Forest on the main board, Maybe on the maybeboard, Side on the sideboard.
fn library() -> Vec<Card> {
    vec![
        typed("Sol Ring", "Artifact"),
        typed("Forest", "Basic Land — Forest"),
        typed("Maybe", "Instant"),
        typed("Side", "Sorcery"),
    ]
}

/// A loaded state holding `cards` (the third on the maybeboard and the fourth on the sideboard, when there), with its profile.
fn loaded_with(cards: Vec<Card>, profile: DeckProfile) -> (State, Vec<Effect>) {
    let (mut state, _, ticket, _) = loading(blank());
    let mut d = deck(profile.clone(), cards);
    if let Some(e) = d.entries.get_mut(2) {
        e.deck_card.board = Board::Maybeboard;
    }
    if let Some(e) = d.entries.get_mut(3) {
        e.deck_card.board = Board::Sideboard;
    }
    assert!(
        state
            .update(Action::ProfileLoaded {
                ticket,
                profile: Box::new(profile),
            })
            .is_empty()
    );
    let effects = state.update(Action::Loaded {
        ticket,
        deck: Box::new(d),
        zone: Box::default(),
    });
    (state, effects)
}

fn loaded() -> (State, Vec<Card>) {
    let cards = library();
    let (state, _) = loaded_with(cards.clone(), deck_profile("Deck"));
    (state, cards)
}

#[test]
fn the_screen_starts_loading_with_main_and_the_command_zone_on() {
    let state = State::new();
    assert!(!state.is_loaded());
    assert_eq!(state.group_by(), GroupByOption::CardType);
    assert_eq!(state.boards(), Boards::default());
    assert!(state.show_command_zone());
    assert!(!state.show_tokens());
    assert!(state.profile().is_none());
    assert!(state.quick_add().is_none());
    assert!(state.tokens(&blank()).is_none());
}

#[test]
fn a_load_lands_the_deck_offers_the_hint_and_refilters() {
    let (state, effects) = loaded_with(library(), deck_profile("Deck"));
    assert!(state.is_loaded());
    assert_eq!(
        state.profile().map(|p| p.name.to_string()),
        Some("Deck".to_owned())
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::Refilter, Effect::OfferHint(OneTimeHint::DeckCards)]
    ));
    assert_eq!(state.filter_cards().len(), 4);
    let display = state.display(&blank());
    assert_eq!(display.lands.len(), 1);
    assert_eq!(display.maybe.len(), 1);
    assert!(!state.no_cards(&display));
}

#[test]
fn an_empty_deck_says_no_cards_and_saves_the_hint() {
    let (state, effects) = loaded_with(Vec::new(), deck_profile("Empty"));
    assert!(matches!(effects.as_slice(), [Effect::Refilter]));
    assert!(state.no_cards(&state.display(&blank())));
}

#[test]
fn the_hint_waits_for_the_first_card() {
    let (mut state, _) = loaded_with(Vec::new(), deck_profile("Empty"));
    let result = card("Sol Ring");
    let effects = state.update(Action::AddCard(Box::new(result.clone())));
    let [Effect::FetchPrintings { ticket, .. }] = effects.as_slice() else {
        panic!("an add asks for the printings: {effects:?}");
    };
    let effects = state.update(Action::PrintingsLoaded {
        ticket: *ticket,
        printings: Vec::new(),
    });
    let [Effect::CreateCard { ticket, .. }] = effects.as_slice() else {
        panic!("an add creates the card");
    };
    let ticket = *ticket;
    let created = deck(deck_profile("Empty"), vec![result]).entries.remove(0);
    let effects = state.update(Action::Created {
        ticket,
        deck_card: Box::new(created.deck_card),
    });
    assert!(matches!(
        effects.last(),
        Some(Effect::OfferHint(OneTimeHint::DeckCards))
    ));
}

#[test]
fn a_gone_deck_is_replaced_by_the_deck_list() {
    let (mut state, _, ticket, _) = loading(blank());
    assert!(matches!(
        state.update(Action::Gone { ticket }).as_slice(),
        [Effect::Replace(Destination::DeckList)]
    ));
    assert!(!state.is_loaded());
}

#[test]
fn a_failed_load_keeps_the_skeletons() {
    let (mut state, _, ticket, _) = loading(blank());
    assert!(state.update(Action::Failed { ticket }).is_empty());
    assert!(!state.is_loaded());
    assert!(!state.no_cards(&state.display(&blank())));
}

#[test]
fn a_failed_load_reads_failed_until_it_goes_again() {
    let (mut state, deck_id, ticket, tokens) = loading(blank());
    let _ = state.update(Action::Failed { ticket: tokens });
    assert!(!state.load_failed(), "the tokens are no dead end");
    let _ = state.update(Action::Failed { ticket });
    assert!(state.load_failed());
    assert_eq!(LOAD_FAILED, "Couldn't load this deck");

    let effects = state.update(Action::Load {
        deck_id,
        filter: Box::new(blank()),
    });
    assert!(!state.load_failed(), "Retry goes back to the skeletons");
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::FetchDeck { .. })),
        "{effects:?}"
    );
}

#[test]
fn a_loaded_deck_brings_its_own_profile() {
    let cards = library();
    let mut profile = deck_profile("Elves");
    profile.commander_id = Some(id(&cards[1]));
    let mut d = deck(profile, cards.clone());
    d.command_zone_cards = vec![cards[1].clone()];
    let zone = Zone::of_deck(&d);
    let (mut state, _, ticket, _) = loading(blank());
    let _ = state.update(Action::Loaded {
        ticket,
        deck: Box::new(d),
        zone: Box::new(zone),
    });
    assert!(state.is_loaded());
    assert_eq!(
        state.profile().map(|p| p.name.to_string()),
        Some("Elves".to_owned()),
        "the head and the rows wait for the profile"
    );
    let shown = state.deck().expect("the deck as shown");
    assert_eq!(shown.deck_profile.commander_id, Some(id(&cards[1])));
}

#[test]
fn a_remembered_filter_raises_no_toast_once_the_deck_lands() {
    let (mut state, _, ticket, _) = loading(CardQueryBuilder::with_name_contains("ring"));
    let effects = state.update(Action::Loaded {
        ticket,
        deck: Box::new(deck(deck_profile("D"), library())),
        zone: Box::default(),
    });
    assert!(toasts(&effects).is_empty(), "the dock shows the filter");
    assert!(effects.iter().any(|e| matches!(e, Effect::Refilter)));
}

#[test]
fn a_late_reply_is_ignored() {
    let (mut state, _, old, old_tokens) = loading(blank());
    let _ = state.update(Action::Load {
        deck_id: Uuid::new_v4(),
        filter: Box::new(blank()),
    });
    let _ = state.update(Action::ProfileLoaded {
        ticket: old,
        profile: Box::new(deck_profile("Old")),
    });
    let effects = state.update(Action::Loaded {
        ticket: old,
        deck: Box::new(deck(deck_profile("Old"), library())),
        zone: Box::default(),
    });
    assert!(effects.is_empty());
    assert!(!state.is_loaded());
    assert!(state.profile().is_none());
    let _ = state.update(Action::TokensLoaded {
        ticket: old_tokens,
        tokens: vec![card("Treasure")],
    });
    assert!(state.tokens(&blank()).is_none());
}

#[test]
fn the_zone_leaves_the_lists_and_leads_the_featured_strip() {
    let cards = library();
    let mut profile = deck_profile("D");
    profile.format = Some(Format::Oathbreaker);
    let (mut state, _, ticket, _) = loading(blank());
    let _ = state.update(Action::ProfileLoaded {
        ticket,
        profile: Box::new(profile.clone()),
    });
    let mut d = deck(profile, cards.clone());
    d.entries[0].deck_card.mvp_at = Some(Utc::now());
    let zone = Zone {
        commander: Some(cards[1].clone()),
        ..Zone::default()
    };
    let _ = state.update(Action::Loaded {
        ticket,
        deck: Box::new(d),
        zone: Box::new(zone),
    });
    let display = state.display(&blank());
    assert!(display.lands.is_empty(), "the Forest sits in the zone");
    assert_eq!(display.zone.len(), 1);
    let featured: Vec<(String, &str)> = state
        .featured()
        .into_iter()
        .map(|(c, r)| (c.scryfall_data.name, r))
        .collect();
    assert_eq!(
        featured,
        [
            ("Forest".to_owned(), "Oathbreaker"),
            ("Sol Ring".to_owned(), MVP)
        ]
    );
}

#[test]
fn zone_requests_follow_the_fetch_order() {
    let mut profile = deck_profile("D");
    let (c, p, b, s) = (
        Uuid::new_v4(),
        Uuid::new_v4(),
        Uuid::new_v4(),
        Uuid::new_v4(),
    );
    profile.commander_id = Some(c);
    profile.partner_commander_id = Some(p);
    profile.background_id = Some(b);
    profile.signature_spell_id = Some(s);
    assert_eq!(
        zone_requests(&profile),
        [
            (Slot::Commander, c),
            (Slot::SignatureSpell, s),
            (Slot::Partner, p),
            (Slot::Background, b)
        ]
    );
    assert_eq!(zone_requests(&deck_profile("none")), []);
}

#[test]
fn the_featured_cards_hold_their_place_only_for_a_deck_that_has_some() {
    let bare = deck_profile("No commander");
    let mut commanded = deck_profile("Commander");
    commanded.commander_id = Some(Uuid::new_v4());
    assert!(holds_featured(None, None), "nothing known yet");
    assert!(holds_featured(Some(&commanded), None));
    assert!(!holds_featured(Some(&bare), None), "no empty space");
    assert!(
        holds_featured(Some(&bare), Some(1)),
        "an MVP is featured with no commander"
    );
    assert!(!holds_featured(Some(&commanded), Some(0)));
}

#[test]
fn tokens_land_sorted_and_a_failure_reads_as_none() {
    let (mut state, _, _, tokens) = loading(blank());
    let _ = state.update(Action::TokensLoaded {
        ticket: tokens,
        tokens: vec![card("Treasure"), card("Clue")],
    });
    let names: Vec<String> = state
        .tokens(&blank())
        .unwrap()
        .into_iter()
        .map(|c| c.scryfall_data.name)
        .collect();
    assert_eq!(names, ["Clue", "Treasure"]);

    let (mut state, _, _, tokens) = loading(blank());
    let _ = state.update(Action::Failed { ticket: tokens });
    assert_eq!(state.tokens(&blank()), Some(Vec::new()));
}

#[test]
fn group_by_collapses_the_expanded_row() {
    let (mut state, _) = loaded();
    let effects = state.update(Action::PickGroupBy(GroupByOption::Cmc));
    assert!(matches!(effects.as_slice(), [Effect::Collapse]));
    assert_eq!(state.group_by(), GroupByOption::Cmc);
}

#[test]
fn back_to_the_screen_brings_the_view_back_over_a_fresh_load() {
    let (mut left, _) = loaded();
    let _ = left.update(Action::PickGroupBy(GroupByOption::Cmc));
    let _ = left.update(Action::ToggleTokens);
    let _ = left.update(Action::ToggleSection("Creature".to_owned()));
    let place = left.place();

    let (mut state, _) = loaded();
    assert_eq!(state.group_by(), GroupByOption::CardType, "a fresh visit");
    let effects = state.update(Action::Return(Box::new(place)));
    assert!(effects.is_empty());
    assert_eq!(state.group_by(), GroupByOption::Cmc);
    assert!(state.show_tokens());
    assert!(state.is_collapsed("Creature"));
    assert_eq!(state.place(), left.place());
}

#[test]
fn flagged_comes_back_on_when_the_return_lands_before_the_deck() {
    let (mut left, _) = loaded();
    left.entries[2].deck_card.flagged = true;
    let _ = left.update(Action::ToggleFlaggedOnly);
    assert!(left.flagged_only());
    let place = left.place();

    let (mut state, _, ticket, _) = loading(blank());
    let _ = state.update(Action::Return(Box::new(place)));
    assert!(
        state.flagged_only(),
        "the deck hasn't loaded, so its flags aren't known yet"
    );
    let mut d = deck(deck_profile("Deck"), library());
    d.entries[2].deck_card.flagged = true;
    let _ = state.update(Action::Loaded {
        ticket,
        deck: Box::new(d),
        zone: Box::default(),
    });
    assert!(
        state.flagged_only(),
        "the flagged card is there once it lands"
    );
}

#[test]
fn boards_keep_one_on_and_gray_out_when_empty() {
    let (mut state, _) = loaded_with(vec![card("Main")], deck_profile("D"));
    assert!(!state.board_enabled(Board::Maybeboard));
    assert!(state.board_enabled(Board::Deck));
    let effects = state.update(Action::ToggleBoard(Board::Deck));
    assert!(matches!(
        effects.as_slice(),
        [Effect::Collapse, Effect::Refilter]
    ));
    assert!(state.board_on(Board::Deck), "the last board snaps back on");

    let (mut state, _) = loaded();
    assert!(state.board_enabled(Board::Maybeboard));
    let _ = state.update(Action::ToggleBoard(Board::Maybeboard));
    let _ = state.update(Action::ToggleBoard(Board::Deck));
    assert!(!state.board_on(Board::Deck));
    assert!(!state.no_cards(&state.display(&blank())), "Main is off");
    assert!(
        state.no_cards(&Display::default()),
        "Main is off and the boards on list nothing"
    );
}

#[test]
fn show_chips_and_sections_toggle() {
    let (mut state, _) = loaded();
    assert!(state.update(Action::ToggleTokens).is_empty());
    assert!(state.show_tokens());
    let _ = state.update(Action::ToggleCommandZone);
    assert!(!state.show_command_zone());
    let _ = state.update(Action::ToggleSection(LANDS_KEY.to_owned()));
    let _ = state.update(Action::ToggleSection(MAYBEBOARD_KEY.to_owned()));
    assert!(state.is_collapsed(LANDS_KEY) && state.is_collapsed(MAYBEBOARD_KEY));
    let _ = state.update(Action::ToggleSection(LANDS_KEY.to_owned()));
    assert!(!state.is_collapsed(LANDS_KEY));
}

#[test]
fn fold_all_collapses_every_section_and_opens_them_again() {
    let (mut state, _) = loaded();
    let keys = vec![LANDS_KEY.to_owned(), MAYBEBOARD_KEY.to_owned()];
    assert!(!state.all_collapsed(&keys));
    assert!(
        state
            .update(Action::SetSections {
                keys: keys.clone(),
                collapsed: true,
            })
            .is_empty()
    );
    assert!(state.all_collapsed(&keys));
    let _ = state.update(Action::ToggleSection(LANDS_KEY.to_owned()));
    assert!(!state.all_collapsed(&keys) && state.is_collapsed(MAYBEBOARD_KEY));
    let _ = state.update(Action::SetSections {
        keys,
        collapsed: false,
    });
    assert!(!state.is_collapsed(LANDS_KEY) && !state.is_collapsed(MAYBEBOARD_KEY));
    assert!(!state.all_collapsed(&[]));
}

#[test]
fn the_groups_follow_the_applied_filter_and_the_boards_the_live_one() {
    let (mut state, _) = loaded();
    let live = CardQueryBuilder::with_name_contains("zzz");
    let display = state.display(&live);
    assert_eq!(display.lands.len(), 1, "the groups wait for the apply");
    assert!(display.maybe.is_empty(), "the maybeboard follows the draft");
    assert!(
        state
            .update(Action::Filter(Box::new(live.clone())))
            .is_empty()
    );
    let display = state.display(&live);
    assert_eq!(display.lands, []);
    assert!(state.no_cards(&display));
}

#[test]
fn reset_filter_clears_and_collapses_with_no_toast() {
    let (mut state, _) = loaded();
    let _ = state.update(Action::Filter(Box::new(
        CardQueryBuilder::with_name_contains("zzz"),
    )));
    let effects = state.update(Action::ResetFilter);
    assert!(matches!(
        effects.as_slice(),
        [Effect::ClearFilter, Effect::Collapse, Effect::Refilter,]
    ));
    assert_eq!(state.display(&blank()).lands.len(), 1);
}

#[test]
fn quick_add_debounces_searches_and_shows_results() {
    let (mut state, _) = loaded();
    assert!(state.update(Action::Type("s".to_owned())).is_empty());
    assert!(state.quick_add().is_none(), "one letter does not search");
    let effects = state.update(Action::Type("sol".to_owned()));
    let [Effect::Debounce { ticket, wait }] = effects.as_slice() else {
        panic!("a long enough query waits: {effects:?}");
    };
    assert_eq!(*wait, timing::QUICK_ADD_DEBOUNCE);
    assert_eq!(state.quick_add(), Some(QuickAddResults::Searching));
    let ticket = *ticket;
    let effects = state.update(Action::Debounced { ticket });
    let [
        Effect::SearchCards {
            ticket: searched, ..
        },
    ] = effects.as_slice()
    else {
        panic!("the debounce searches: {effects:?}");
    };
    assert_eq!(*searched, ticket);
    let _ = state.update(Action::Searched {
        ticket,
        cards: Vec::new(),
    });
    assert_eq!(
        state.quick_add(),
        Some(QuickAddResults::InDeck("Sol Ring".to_owned())),
        "an empty search the deck's Sol Ring answers says so"
    );
}

#[test]
fn quick_add_query_turns_synergy_off_and_sorts_by_best_match() {
    let query = quick_add_query("  sol ");
    assert_eq!(query.name_contains(), Some("sol"));
    assert_eq!(query.sort(), Some(CardSortKey::BestMatch));
}

#[test]
fn a_late_search_reply_is_ignored() {
    let (mut state, _) = loaded();
    let first = debounce(&state.update(Action::Type("sol".to_owned())));
    let _ = state.update(Action::Debounced { ticket: first });
    let second = debounce(&state.update(Action::Type("sol r".to_owned())));
    assert!(state.update(Action::Debounced { ticket: first }).is_empty());
    let _ = state.update(Action::Searched {
        ticket: first,
        cards: vec![card("Soldier")],
    });
    assert_eq!(state.quick_add(), Some(QuickAddResults::Searching));
    let _ = state.update(Action::Debounced { ticket: second });
    let _ = state.update(Action::Searched {
        ticket: second,
        cards: vec![card("Sol Ring")],
    });
    let Some(QuickAddResults::Found(found)) = state.quick_add() else {
        panic!("the newer reply shows");
    };
    assert_eq!(found[0].scryfall_data.name, "Sol Ring");
}

#[test]
fn a_failed_search_closes_and_clear_empties() {
    let (mut state, _) = loaded();
    let ticket = debounce(&state.update(Action::Type("sol".to_owned())));
    let _ = state.update(Action::Debounced { ticket });
    let _ = state.update(Action::Failed { ticket });
    assert!(state.quick_add().is_none());

    let ticket = debounce(&state.update(Action::Type("sol".to_owned())));
    let _ = state.update(Action::ClearQuickAdd);
    assert_eq!(state.quick_query(), "");
    assert!(state.quick_add().is_none());
    assert!(state.update(Action::Debounced { ticket }).is_empty());
}

#[test]
fn closing_quick_add_keeps_the_text_and_a_late_reply_leaves_it_shut() {
    let (mut state, _) = loaded();
    let ticket = debounce(&state.update(Action::Type("sol".to_owned())));
    let _ = state.update(Action::Debounced { ticket });
    assert!(state.update(Action::CloseQuickAdd).is_empty());
    let _ = state.update(Action::Searched {
        ticket,
        cards: vec![card("Sol Ring")],
    });
    assert!(state.quick_add().is_none(), "a late reply opens nothing");
    assert_eq!(state.quick_query(), "sol", "the text stays");

    let _ = state.update(Action::Type("sol r".to_owned()));
    assert!(state.quick_add().is_some(), "the next edit opens it again");
}

#[test]
fn a_quick_add_joins_the_deck_records_undo_and_toasts() {
    let (mut state, _) = loaded();
    let ticket = debounce(&state.update(Action::Type("arc".to_owned())));
    let _ = state.update(Action::Debounced { ticket });
    let signet = card("Arcane Signet");
    let _ = state.update(Action::Searched {
        ticket,
        cards: vec![signet.clone()],
    });
    let effects = state.update(Action::AddCard(Box::new(signet.clone())));
    let [Effect::FetchPrintings { ticket, oracle_id }] = effects.as_slice() else {
        panic!("an add asks for the card's printings first: {effects:?}");
    };
    assert_eq!(Some(*oracle_id), signet.scryfall_data.oracle_id);
    assert!(state.quick_add().is_none(), "the pick closes the results");
    assert_eq!(state.quick_query(), "", "and clears the search");
    let effects = state.update(Action::PrintingsLoaded {
        ticket: *ticket,
        printings: Vec::new(),
    });
    let [
        Effect::CreateCard {
            ticket,
            op: Op::QuickAddCard,
            request,
            ..
        },
    ] = effects.as_slice()
    else {
        panic!("with no regular printing the pick is added as it is: {effects:?}");
    };
    assert_eq!(request.quantity, 1);
    assert_eq!(request.scryfall_data_id, id(&signet).to_string());
    let ticket = *ticket;
    let deck_card = deck(deck_profile("D"), vec![signet.clone()]).entries[0]
        .deck_card
        .clone();
    let effects = state.update(Action::Created {
        ticket,
        deck_card: Box::new(deck_card.clone()),
    });
    assert!(matches!(effects.first(), Some(Effect::Refilter)));
    assert_eq!(
        undo_records(&effects),
        [UndoAction::Added {
            card_id: id(&signet),
            card_name: "Arcane Signet".to_owned()
        }]
    );
    assert_eq!(
        toasts(&effects),
        [(ToastKind::Info, "Added Arcane Signet".to_owned())]
    );
    assert!(state.row(id(&signet)).is_some());
    assert!(
        state
            .update(Action::Created {
                ticket,
                deck_card: Box::new(deck_card)
            })
            .is_empty(),
        "a reply lands once"
    );
}

#[test]
fn the_deck_total_counts_every_board() {
    let (state, _) = loaded();
    assert_eq!(
        state.deck_total(),
        4,
        "main, maybe and side copies all count"
    );
}

#[test]
fn a_card_at_99_copies_takes_no_more_and_still_goes_down() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    while state.quantity(ring) < 99 {
        let _ = state.update(Action::ChangeQuantity {
            card_id: ring,
            delta: 1,
        });
    }
    assert!(
        state
            .update(Action::ChangeQuantity {
                card_id: ring,
                delta: 1,
            })
            .is_empty(),
        "a raise past 99 is dropped"
    );
    assert_eq!(state.quantity(ring), 99);
    let _ = state.update(Action::ChangeQuantity {
        card_id: ring,
        delta: -1,
    });
    assert_eq!(state.quantity(ring), 98);
}

#[test]
fn taps_fold_into_one_write_with_the_burst_net() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let effects = state.update(Action::ChangeQuantity {
        card_id: ring,
        delta: 1,
    });
    assert_eq!(undo_records(&effects), [sol_ring_quantity(ring, 1, 1)]);
    let first = debounce(&effects);
    let effects = state.update(Action::ChangeQuantity {
        card_id: ring,
        delta: 1,
    });
    assert!(matches!(
        effects.first(),
        Some(Effect::ForgetQuantityChange { card_id, net: 1, baseline: 1 }) if *card_id == ring
    ));
    assert_eq!(
        undo_records(&effects),
        [sol_ring_quantity(ring, 2, 1)],
        "the burst's taps fold into one entry"
    );
    let second = debounce(&effects);
    assert_eq!(state.quantity(ring), 3, "the row changes at once");
    assert!(
        state.update(Action::Debounced { ticket: first }).is_empty(),
        "an older tap's debounce"
    );
    let effects = state.update(Action::Debounced { ticket: second });
    let [
        Effect::PatchCard {
            ticket,
            card_id,
            request,
            op: Op::ChangeQuantity,
            ..
        },
    ] = effects.as_slice()
    else {
        panic!("the burst writes: {effects:?}");
    };
    assert_eq!(*card_id, ring);
    assert!(matches!(request.quantity, Patch::Set(Some(3))));
    let ticket = *ticket;
    let deck_card = state.entries[0].deck_card.clone();
    let effects = state.update(Action::Patched {
        ticket,
        deck_card: Box::new(deck_card),
    });
    assert_eq!(
        undo_records(&effects),
        [],
        "the entry went on the log with the taps"
    );
}

#[test]
fn a_burst_that_nets_out_writes_nothing() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let _ = state.update(Action::ChangeQuantity {
        card_id: ring,
        delta: 1,
    });
    let ticket = debounce(&state.update(Action::ChangeQuantity {
        card_id: ring,
        delta: -1,
    }));
    assert!(state.update(Action::Debounced { ticket }).is_empty());
}

#[test]
fn a_tap_past_i32_is_dropped() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    assert!(
        state
            .update(Action::ChangeQuantity {
                card_id: ring,
                delta: i32::MAX,
            })
            .is_empty()
    );
    assert_eq!(state.quantity(ring), 1);
    assert!(state.update(Action::Leave).is_empty(), "no burst opened");
}

#[test]
fn a_failed_write_rolls_the_burst_back() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let ticket = debounce(&state.update(Action::ChangeQuantity {
        card_id: ring,
        delta: 2,
    }));
    let effects = state.update(Action::Debounced { ticket });
    let [Effect::PatchCard { ticket, .. }] = effects.as_slice() else {
        panic!("the burst writes");
    };
    let effects = state.update(Action::Failed { ticket: *ticket });
    assert!(
        matches!(
            effects.as_slice(),
            [Effect::ForgetQuantityChange { card_id, net: 2, baseline: 1 }, Effect::Refilter] if *card_id == ring
        ),
        "the burst's entry comes back off the log: {effects:?}"
    );
    assert_eq!(state.quantity(ring), 1);
}

fn sol_ring_quantity(ring: Uuid, net: i32, baseline: i32) -> UndoAction {
    UndoAction::QuantityChanged {
        card_id: ring,
        card_name: "Sol Ring".to_owned(),
        net,
        baseline,
    }
}

/// The client's undo log for one deck, kept as the client keeps it from `effects`.
fn keep_log(log: &mut Vec<UndoAction>, effects: &[Effect]) {
    for effect in effects {
        if let Effect::RecordUndo(action) = effect {
            log.push((**action).clone());
        } else if let Effect::ForgetQuantityChange {
            card_id,
            net,
            baseline,
        } = effect
        {
            let entry = Logged {
                net: *net,
                baseline: *baseline,
            };
            if let Some(at) = log.iter().rposition(|a| entry.is(*card_id, a)) {
                log.remove(at);
            }
        }
    }
}

/// A quantity tap, with the client keeping its log.
fn tap(state: &mut State, log: &mut Vec<UndoAction>, card_id: Uuid, delta: i32) -> Vec<Effect> {
    let effects = state.update(Action::ChangeQuantity { card_id, delta });
    keep_log(log, &effects);
    effects
}

/// The client's Undo: pops the newest entry and hands it in.
fn undo(state: &mut State, log: &mut Vec<UndoAction>) -> Vec<Effect> {
    let popped = log.pop().expect("something to undo");
    let effects = state.update(Action::Undo(Box::new(popped)));
    keep_log(log, &effects);
    effects
}

/// Lets `ticket`'s debounce run and the write it sends land.
fn land(state: &mut State, log: &mut Vec<UndoAction>, ticket: Ticket) {
    let effects = state.update(Action::Debounced { ticket });
    keep_log(log, &effects);
    let Some(Effect::PatchCard {
        ticket, card_id, ..
    }) = effects.first()
    else {
        panic!("the burst writes: {effects:?}");
    };
    let mut deck_card = state.entry(*card_id).expect("the row").deck_card.clone();
    deck_card.quantity = Quantity::new(state.quantity(*card_id)).expect("a quantity");
    let effects = state.update(Action::Patched {
        ticket: *ticket,
        deck_card: Box::new(deck_card),
    });
    keep_log(log, &effects);
}

#[test]
fn undo_right_after_a_tap_takes_the_tap_back_before_its_write_lands() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let older = UndoAction::FlagToggled {
        card_id: id(&cards[1]),
        card_name: "Unflagged".to_owned(),
        before: true,
    };
    let mut log = vec![older.clone()];

    let _ = tap(&mut state, &mut log, ring, 1);
    assert_eq!(state.quantity(ring), 2);
    let _ = undo(&mut state, &mut log);

    assert_eq!(state.quantity(ring), 1, "the + is taken back");
    assert_eq!(log, [older], "the Unflag before it stays");
}

#[test]
fn a_tap_after_two_undos_inside_one_burst_records_its_own_entry() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let mut log = Vec::new();
    let first = debounce(&tap(&mut state, &mut log, ring, 1));
    land(&mut state, &mut log, first);
    let _ = tap(&mut state, &mut log, ring, 1);
    assert_eq!(
        log,
        [sol_ring_quantity(ring, 1, 1), sol_ring_quantity(ring, 1, 2)]
    );

    let _ = undo(&mut state, &mut log);
    let _ = undo(&mut state, &mut log);
    assert_eq!(state.quantity(ring), 1);
    let _ = tap(&mut state, &mut log, ring, 1);

    assert_eq!(state.quantity(ring), 2);
    assert_eq!(
        log,
        [sol_ring_quantity(ring, 1, 1)],
        "the + has its own entry"
    );
    let _ = undo(&mut state, &mut log);
    assert_eq!(
        state.quantity(ring),
        1,
        "and Undo takes it back to one copy"
    );
}

#[test]
fn a_failed_write_whose_entry_undo_took_takes_nothing_else_off() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let older = sol_ring_quantity(ring, 1, 2);
    let mut log = vec![older.clone()];
    let ticket = debounce(&tap(&mut state, &mut log, ring, 1));
    let effects = state.update(Action::Debounced { ticket });
    let Some(Effect::PatchCard { ticket, .. }) = effects.first() else {
        panic!("the burst writes: {effects:?}");
    };
    let ticket = *ticket;

    let _ = undo(&mut state, &mut log);
    let effects = state.update(Action::Failed { ticket });
    keep_log(&mut log, &effects);

    assert!(
        !effects
            .iter()
            .any(|e| matches!(e, Effect::ForgetQuantityChange { .. })),
        "{effects:?}"
    );
    assert_eq!(log, [older]);
}

#[test]
fn a_tap_below_one_removes_the_row_and_records_it() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let effects = state.update(Action::ChangeQuantity {
        card_id: ring,
        delta: -1,
    });
    assert!(matches!(
        effects.first(),
        Some(Effect::RecordRemoval { oracle_id, .. }) if *oracle_id == cards[0].scryfall_data.oracle_id
    ));
    let [UndoAction::Removed { baseline: 1, .. }] = undo_records(&effects).as_slice() else {
        panic!("the removal is undoable");
    };
    assert!(toasts(&effects).is_empty(), "{effects:?}");
    assert!(state.row(ring).is_none());
    let ticket = debounce(&effects);
    let effects = state.update(Action::Debounced { ticket });
    let [
        Effect::DeleteCard {
            ticket,
            op: Op::ChangeQuantity,
            ..
        },
    ] = effects.as_slice()
    else {
        panic!("the burst deletes: {effects:?}");
    };
    assert!(state.update(Action::Deleted { ticket: *ticket }).is_empty());
}

#[test]
fn a_failed_delete_puts_the_row_back_and_forgets_its_undo_entry() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let _ = state.update(Action::ChangeQuantity {
        card_id: ring,
        delta: 2,
    });
    let ticket = debounce(&state.update(Action::ChangeQuantity {
        card_id: ring,
        delta: -3,
    }));
    let effects = state.update(Action::Debounced { ticket });
    let [Effect::DeleteCard { ticket, .. }] = effects.as_slice() else {
        panic!("the burst deletes");
    };
    let effects = state.update(Action::Failed { ticket: *ticket });
    assert!(matches!(
        effects.as_slice(),
        [Effect::ForgetRemoval { card_id }, Effect::Refilter] if *card_id == ring
    ));
    assert_eq!(state.quantity(ring), 1, "back at its pre-burst quantity");
}

#[test]
fn land_and_budget_crossings_toast() {
    let cards = vec![typed("Forest", "Basic Land — Forest")];
    let mut profile = deck_profile("D");
    profile.land_target = Some(2);
    let (mut state, _) = loaded_with(cards.clone(), profile);
    let forest = id(&cards[0]);
    let effects = state.update(Action::ChangeQuantity {
        card_id: forest,
        delta: 1,
    });
    assert_eq!(
        toasts(&effects),
        [(ToastKind::Info, "Land target reached (2)".to_owned())]
    );
    let Some(Effect::Toast(toast)) = effects.iter().find(|e| matches!(e, Effect::Toast(_))) else {
        panic!("a toast");
    };
    assert_eq!(toast.duration, NORMAL);
    let effects = state.update(Action::ChangeQuantity {
        card_id: forest,
        delta: -1,
    });
    assert_eq!(
        toasts(&effects),
        [(ToastKind::Warning, "Below land target (2)".to_owned())]
    );

    let mut priced = card("Pricey");
    priced.scryfall_data.prices.usd = Some("30.00".to_owned());
    let mut profile = deck_profile("D");
    profile.price_target = Some(100.0);
    let (mut state, _) = loaded_with(vec![priced.clone()], profile);
    let effects = state.update(Action::ChangeQuantity {
        card_id: id(&priced),
        delta: 1,
    });
    assert_eq!(
        toasts(&effects),
        [(
            ToastKind::Info,
            "Deck at 60% of your $100.00 budget".to_owned()
        )]
    );
}

#[test]
fn leaving_flushes_every_waiting_burst() {
    let (mut state, cards) = loaded();
    let (ring, maybe) = (id(&cards[0]), id(&cards[2]));
    let _ = state.update(Action::ChangeQuantity {
        card_id: ring,
        delta: 2,
    });
    let _ = state.update(Action::ChangeQuantity {
        card_id: maybe,
        delta: -1,
    });
    let effects = state.update(Action::Leave);
    let writes: Vec<(Uuid, Write)> = effects
        .iter()
        .filter_map(|e| {
            if let Effect::Flush { card_id, write, .. } = e {
                Some((*card_id, *write))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(writes, [(ring, Write::Set(3)), (maybe, Write::Delete)]);
    assert!(state.update(Action::Leave).is_empty());
}

#[test]
fn a_move_records_and_toasts_once_the_server_takes_it() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let effects = state.update(Action::MoveTo {
        card_id: ring,
        board: Board::Sideboard,
    });
    assert!(
        undo_records(&effects).is_empty(),
        "nothing to undo yet: {effects:?}"
    );
    assert!(
        toasts(&effects).is_empty(),
        "no word until the server answers: {effects:?}"
    );
    let Some(Effect::PatchCard { ticket, .. }) = effects
        .iter()
        .find(|e| matches!(e, Effect::PatchCard { .. }))
    else {
        panic!("the move patches");
    };
    let Some(mut moved) = state.entries.first().map(|e| e.deck_card.clone()) else {
        panic!("a card");
    };
    moved.board = Board::Sideboard;
    let effects = state.update(Action::Patched {
        ticket: *ticket,
        deck_card: Box::new(moved),
    });
    assert_eq!(
        undo_records(&effects),
        [UndoAction::MovedBoard {
            card_id: ring,
            card_name: "Sol Ring".to_owned(),
            from: Board::Deck,
            starred: None,
        }]
    );
    assert_eq!(
        toasts(&effects),
        [(
            ToastKind::Info,
            "Moved 1 Sol Ring to the sideboard".to_owned()
        )]
    );
}

#[test]
fn a_refused_move_rolls_back_and_leaves_nothing_to_undo() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let effects = state.update(Action::MoveTo {
        card_id: ring,
        board: Board::Sideboard,
    });
    assert_eq!(state.row(ring).map(|r| r.board), Some(Board::Sideboard));
    let Some(Effect::PatchCard {
        ticket,
        request,
        op: Op::MoveBoard,
        ..
    }) = effects
        .iter()
        .find(|e| matches!(e, Effect::PatchCard { .. }))
    else {
        panic!("the move patches");
    };
    assert!(matches!(&request.board, Patch::Set(Some(b)) if b == "sideboard"));
    let failed = state.update(Action::Failed { ticket: *ticket });
    assert!(undo_records(&failed).is_empty(), "{failed:?}");
    assert!(
        toasts(&failed)
            .iter()
            .all(|(kind, _)| *kind != ToastKind::Info),
        "{failed:?}"
    );
    assert_eq!(state.row(ring).map(|r| r.board), Some(Board::Deck));
}

#[test]
fn a_star_adopts_the_servers_time_and_rolls_back_on_failure() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let now = Utc::now();
    let effects = state.update(Action::ToggleMvp { card_id: ring, now });
    let [
        Effect::Refilter,
        Effect::PatchCard {
            ticket, request, ..
        },
    ] = effects.as_slice()
    else {
        panic!("a star patches: {effects:?}");
    };
    assert!(matches!(request.mvp, Patch::Set(Some(true))));
    assert!(state.row(ring).unwrap().mvp);
    let server = now - ChronoDuration::seconds(5);
    let mut deck_card = state.entries[0].deck_card.clone();
    deck_card.mvp_at = Some(server);
    let _ = state.update(Action::Patched {
        ticket: *ticket,
        deck_card: Box::new(deck_card),
    });
    assert_eq!(state.entries[0].deck_card.mvp_at, Some(server));

    let effects = state.update(Action::ToggleMvp { card_id: ring, now });
    let Some(Effect::PatchCard { ticket, .. }) = effects.last() else {
        panic!("an unstar patches");
    };
    assert!(!state.row(ring).unwrap().mvp);
    let _ = state.update(Action::Failed { ticket: *ticket });
    assert_eq!(state.entries[0].deck_card.mvp_at, Some(server));
}

#[test]
fn a_foil_copy_of_the_same_printing_patches_the_finish_alone_and_undoes_back() {
    let (mut state, cards) = loaded();
    let mut shown = cards[0].clone();
    shown.scryfall_data.finishes = vec!["nonfoil".to_owned(), "foil".to_owned()];
    state.entries[0].card.scryfall_data.finishes = shown.scryfall_data.finishes.clone();
    let _ = state.update(Action::OpenPrintings {
        card: Box::new(shown.clone()),
        slot: None,
    });
    let effects = state.update(Action::PickCopy(Box::new(shown), CardFinish::Foil));
    let [
        Effect::PatchCard {
            ticket, request, ..
        },
    ] = effects.as_slice()
    else {
        panic!("a finish patches the card: {effects:?}");
    };
    assert_eq!(request.scryfall_data_id, Patch::Unchanged);
    assert_eq!(request.finish, Patch::Set(Some(CardFinish::Foil)));
    let ticket = *ticket;
    let effects = state.update(Action::Patched {
        ticket,
        deck_card: Box::new(state.entries[0].deck_card.clone()),
    });
    assert_eq!(state.entries[0].deck_card.finish, CardFinish::Foil);
    let [undo] = undo_records(&effects).try_into().unwrap();
    let effects = state.update(Action::Undo(Box::new(undo)));
    assert_eq!(state.entries[0].deck_card.finish, CardFinish::Nonfoil);
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::PatchCard { request, .. }
            if request.finish == Patch::Set(Some(CardFinish::Nonfoil))
                && request.scryfall_data_id == Patch::Unchanged)),
        "{effects:?}"
    );
}

#[test]
fn the_same_copy_picked_again_writes_nothing() {
    let (mut state, cards) = loaded();
    let shown = cards[0].clone();
    let _ = state.update(Action::OpenPrintings {
        card: Box::new(shown.clone()),
        slot: None,
    });
    assert!(
        state
            .update(Action::PickCopy(Box::new(shown), CardFinish::Nonfoil))
            .is_empty()
    );
}

#[test]
fn a_printing_swaps_after_the_server_takes_it() {
    let (mut state, cards) = loaded();
    let old = cards[0].clone();
    let mut new = card("Sol Ring");
    new.scryfall_data.oracle_id = old.scryfall_data.oracle_id;
    let effects = state.update(Action::OpenPrintings {
        card: Box::new(old.clone()),
        slot: None,
    });
    assert!(matches!(effects.as_slice(), [Effect::OpenPrintings]));
    let effects = state.update(Action::PickPrinting(Box::new(new.clone())));
    let [
        Effect::PatchCard {
            ticket,
            card_id,
            op: Op::ChangePrinting,
            ..
        },
    ] = effects.as_slice()
    else {
        panic!("a printing patches the card: {effects:?}");
    };
    assert_eq!(*card_id, id(&old));
    assert!(
        state.row(id(&new)).is_none(),
        "nothing moves before the reply"
    );
    let ticket = *ticket;
    let effects = state.update(Action::Patched {
        ticket,
        deck_card: Box::new(state.entries[0].deck_card.clone()),
    });
    assert_eq!(
        undo_records(&effects),
        [UndoAction::PrintingChanged {
            old_card: Box::new(old.clone()),
            old_finish: CardFinish::Nonfoil,
            new_id: id(&new)
        }]
    );
    assert!(state.row(id(&new)).is_some());
    assert_eq!(state.printing().map(id), Some(id(&new)));
    assert!(
        matches!(effects.first(), Some(Effect::PrintingSwapped { old_id, new_id })
            if *old_id == id(&old) && *new_id == id(&new)),
        "the client moves the open details to the new printing before the list refilters: {effects:?}"
    );
}

#[test]
fn a_zone_printing_patches_the_profile() {
    let commander = card("Boss");
    let (mut state, _, ticket, _) = loading(blank());
    let _ = state.update(Action::Loaded {
        ticket,
        deck: Box::new(deck(deck_profile("D"), Vec::new())),
        zone: Box::new(Zone {
            commander: Some(commander.clone()),
            ..Zone::default()
        }),
    });
    let new = card("Boss");
    let _ = state.update(Action::OpenPrintings {
        card: Box::new(commander.clone()),
        slot: Some(Slot::Commander),
    });
    let effects = state.update(Action::PickPrinting(Box::new(new.clone())));
    let [
        Effect::PatchProfile {
            ticket,
            op: Op::ChangePrinting,
            ..
        },
    ] = effects.as_slice()
    else {
        panic!("a zone printing patches the profile: {effects:?}");
    };
    let effects = state.update(Action::ProfilePatched { ticket: *ticket });
    assert_eq!(
        undo_records(&effects),
        [UndoAction::CommandZonePrintingChanged {
            slot: Slot::Commander,
            old_card: Box::new(commander),
            new_id: id(&new)
        }]
    );
    assert_eq!(state.featured()[0].0.scryfall_data.id, id(&new));
}

#[test]
fn a_zone_printing_reprices_the_deck_the_deck_view_is_handed() {
    let mut forest = card("Forest");
    forest.scryfall_data.prices.usd = Some("0.25".to_owned());
    let mut edgar = card("Edgar Markov");
    edgar.scryfall_data.prices.usd = Some("123.79".to_owned());
    let mut profile = deck_profile("Surfer test");
    profile.commander_id = Some(id(&edgar));
    let mut fetched = deck(profile.clone(), vec![forest]);
    fetched.command_zone_cards = vec![edgar.clone()];
    let (mut state, _, ticket, _) = loading(blank());
    let _ = state.update(Action::ProfileLoaded {
        ticket,
        profile: Box::new(profile),
    });
    let _ = state.update(Action::Loaded {
        ticket,
        deck: Box::new(fetched),
        zone: Box::new(Zone {
            commander: Some(edgar.clone()),
            ..Zone::default()
        }),
    });
    let usd = |state: &State| {
        let deck = state.deck().unwrap();
        DeckMetrics::from_entries_and_command_zone(&deck.entries, &deck.command_zone_cards)
            .total_price_usd
            .map(|v| format!("{v:.2}"))
    };
    assert_eq!(usd(&state), Some("124.04".to_owned()), "as fetched");

    // Judge Gift Cards 2021 #3: a foil-only printing with no USD price.
    let mut judge = edgar.clone();
    judge.scryfall_data.id = Uuid::new_v4();
    judge.scryfall_data.prices.usd = None;
    judge.scryfall_data.prices.usd_foil = Some("112.50".to_owned());
    let _ = state.update(Action::OpenPrintings {
        card: Box::new(edgar),
        slot: Some(Slot::Commander),
    });
    let effects = state.update(Action::PickPrinting(Box::new(judge.clone())));
    let Some(Effect::PatchProfile { ticket, .. }) = effects.first() else {
        panic!("a zone printing patches the profile: {effects:?}");
    };
    let _ = state.update(Action::ProfilePatched { ticket: *ticket });

    assert_eq!(
        usd(&state),
        Some("0.25".to_owned()),
        "the unpriced printing adds nothing, as on load"
    );
    assert_eq!(
        state.deck().unwrap().deck_profile.commander_id,
        Some(id(&judge)),
        "the profile names the printing the zone holds"
    );
}

#[test]
fn undo_takes_a_sent_card_back_out_of_the_deck_it_went_to_leaving_this_one() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let target = Uuid::from_u128(77);
    let sent = || {
        Box::new(UndoAction::SentTo {
            card_id: ring,
            card_name: "Sol Ring".to_owned(),
            deck_id: target,
            deck_name: "Krenko".to_owned(),
            board: Board::Maybeboard,
            copies: 1,
        })
    };
    let effects = state.update(Action::Undo(sent()));
    let [
        Effect::UndoSend {
            ticket,
            deck_id,
            card_id,
            board: Board::Maybeboard,
            copies: 1,
        },
    ] = effects.as_slice()
    else {
        panic!("one undo on the deck it went to: {effects:?}");
    };
    assert_eq!((*deck_id, *card_id), (target, ring));
    assert!(state.row(ring).is_some(), "this deck's own copy stays");
    let landed = state.update(Action::Deleted { ticket: *ticket });
    assert!(
        landed
            .iter()
            .any(|e| matches!(e, Effect::Toast(t) if t.text == "Removed Sol Ring from Krenko")),
        "its toast as the write lands: {landed:?}"
    );

    let effects = state.update(Action::Undo(sent()));
    let [Effect::UndoSend { ticket, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    let left = state.update(Action::UndoLeftAlone { ticket: *ticket });
    assert!(
        left.iter().any(
            |e| matches!(e, Effect::Toast(t) if t.text == "Already changed in Krenko, left as is")
        ),
        "a card that moved boards or left says so, naming the deck: {left:?}"
    );
}

#[test]
fn undo_reverses_an_add() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let effects = state.update(Action::Undo(Box::new(UndoAction::Added {
        card_id: ring,
        card_name: "Sol Ring".to_owned(),
    })));
    assert!(matches!(
        effects.as_slice(),
        [Effect::Refilter, Effect::DeleteCard { op: Op::Undo, .. }]
    ));
    assert!(state.row(ring).is_none());
}

#[test]
fn undo_re_adds_a_removal_and_drops_it_on_failure() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let entry = state.entries[0].clone();
    let removal = state.update(Action::ChangeQuantity {
        card_id: ring,
        delta: -1,
    });
    assert!(state.row(ring).is_none());
    let effects = state.update(Action::Undo(Box::new(UndoAction::Removed {
        entry: Box::new(entry),
        baseline: 3,
    })));
    assert_eq!(state.quantity(ring), 3);
    let Some(Effect::CreateCard {
        ticket, request, ..
    }) = effects.last()
    else {
        panic!("undo re-creates the card");
    };
    assert_eq!(request.quantity, 3);
    let _ = state.update(Action::Failed { ticket: *ticket });
    assert!(state.row(ring).is_none());
    drop(removal);
}

#[test]
fn undo_re_adds_a_copy_stored_nonfoil_on_a_foil_only_printing_as_foil() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let mut entry = state.entries[0].clone();
    entry.card.scryfall_data.finishes = vec!["foil".to_owned()];
    entry.deck_card.finish = CardFinish::Nonfoil;
    let _ = state.update(Action::ChangeQuantity {
        card_id: ring,
        delta: -3,
    });
    let effects = state.update(Action::Undo(Box::new(UndoAction::Removed {
        entry: Box::new(entry),
        baseline: 3,
    })));
    let Some(Effect::CreateCard { request, .. }) = effects.last() else {
        panic!("undo re-creates the card: {effects:?}");
    };
    assert_eq!(
        request.finish,
        Some(CardFinish::Foil),
        "the re-add asks for the finish the row shows, which the printing is sold in"
    );
}

#[test]
fn undoing_a_removal_takes_its_removal_signal_back() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let entry = state.entries[0].clone();
    let removal = state.update(Action::ChangeQuantity {
        card_id: ring,
        delta: -1,
    });
    let deck = removal.iter().find_map(|e| {
        if let Effect::RecordRemoval { deck_id, .. } = e {
            Some(*deck_id)
        } else {
            None
        }
    });
    let effects = state.update(Action::Undo(Box::new(UndoAction::Removed {
        entry: Box::new(entry),
        baseline: 3,
    })));
    let taken_back = effects.iter().find_map(|e| {
        if let Effect::TakeBackRemoval { deck_id, oracle_id } = e {
            Some((*deck_id, *oracle_id))
        } else {
            None
        }
    });
    assert_eq!(
        taken_back,
        deck.map(|d| (d, cards[0].scryfall_data.oracle_id))
    );
}

#[test]
fn undo_of_a_quantity_taps_the_inverse_without_recording() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let effects = state.update(Action::Undo(Box::new(UndoAction::QuantityChanged {
        card_id: ring,
        card_name: "Sol Ring".to_owned(),
        net: -2,
        baseline: 3,
    })));
    assert_eq!(state.quantity(ring), 3);
    let ticket = debounce(&effects);
    let effects = state.update(Action::Debounced { ticket });
    let [Effect::PatchCard { ticket, .. }] = effects.as_slice() else {
        panic!("the inverse writes");
    };
    let effects = state.update(Action::Patched {
        ticket: *ticket,
        deck_card: Box::new(state.entries[0].deck_card.clone()),
    });
    assert!(undo_records(&effects).is_empty(), "no ping-pong");
}

#[test]
fn undo_moves_back_without_its_own_move_toast() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let effects = state.update(Action::Undo(Box::new(UndoAction::MovedBoard {
        card_id: ring,
        card_name: "Sol Ring".to_owned(),
        from: Board::Maybeboard,
        starred: None,
    })));
    assert!(toasts(&effects).is_empty(), "the toast waits for the move");
    assert_eq!(undo_records(&effects), []);
    assert_eq!(state.row(ring).map(|r| r.board), Some(Board::Maybeboard));
    let Some(Effect::PatchCard { ticket, .. }) = effects
        .iter()
        .find(|e| matches!(e, Effect::PatchCard { .. }))
    else {
        panic!("undo moves it: {effects:?}");
    };
    let landed = state.update(Action::Patched {
        ticket: *ticket,
        deck_card: Box::new(state.entries[0].deck_card.clone()),
    });
    assert_eq!(
        toasts(&landed),
        [(ToastKind::Info, "Sol Ring back to maybeboard".to_owned())]
    );
}

#[test]
fn undo_restores_a_printing() {
    let (mut state, cards) = loaded();
    let old = card("Sol Ring");
    let effects = state.update(Action::Undo(Box::new(UndoAction::PrintingChanged {
        old_card: Box::new(old.clone()),
        old_finish: CardFinish::Nonfoil,
        new_id: id(&cards[0]),
    })));
    assert!(state.row(id(&old)).is_some());
    assert!(matches!(
        effects.last(),
        Some(Effect::PatchCard { op: Op::Undo, card_id, .. }) if *card_id == id(&cards[0])
    ));
    assert!(
        matches!(effects.first(), Some(Effect::PrintingSwapped { old_id, new_id })
            if *old_id == id(&cards[0]) && *new_id == id(&old)),
        "undo moves the open details back too: {effects:?}"
    );
}

#[test]
fn a_stale_undo_says_already_changed() {
    let (mut state, cards) = loaded();
    let gone = Uuid::new_v4();
    for action in [
        UndoAction::Added {
            card_id: gone,
            card_name: "Gone".to_owned(),
        },
        UndoAction::Removed {
            entry: Box::new(state.entries[0].clone()),
            baseline: 1,
        },
        UndoAction::QuantityChanged {
            card_id: id(&cards[0]),
            card_name: "Sol Ring".to_owned(),
            net: i32::MIN,
            baseline: 1,
        },
        UndoAction::CommandZonePrintingChanged {
            slot: Slot::Commander,
            old_card: Box::new(card("Boss")),
            new_id: gone,
        },
    ] {
        let effects = state.update(Action::Undo(Box::new(action)));
        assert_eq!(
            toasts(&effects),
            [(ToastKind::Info, ALREADY_CHANGED.to_owned())]
        );
        assert_eq!(effects.len(), 1);
    }
}

#[test]
fn the_action_bar_navigates() {
    let (mut state, _, _, _) = loading(blank());
    let deck_id = state.deck_id().unwrap();
    assert!(matches!(
        state.update(Action::Back).as_slice(),
        [Effect::Navigate(Destination::Previous)]
    ));
    assert!(matches!(
        state.update(Action::OpenAdd).as_slice(),
        [Effect::Navigate(Destination::AddCards(d))] if *d == deck_id
    ));
    assert!(matches!(
        state.update(Action::OpenRemove).as_slice(),
        [Effect::Navigate(Destination::RemoveCards(d))] if *d == deck_id
    ));
}

#[test]
fn copies_count_quantities() {
    let (mut state, cards) = loaded();
    let _ = state.update(Action::ChangeQuantity {
        card_id: id(&cards[0]),
        delta: 3,
    });
    assert_eq!(state.copies(&cards[..2]), 5);
    assert_eq!(state.copies(&[card("stranger")]), 1);
}

#[test]
fn the_copy_matches_the_app() {
    assert_eq!(TITLE, "Cards");
    assert_eq!(HINT_TITLE, "Browsing your deck");
    assert_eq!(QUICK_ADD, "Quick add");
    assert_eq!(QUICK_ADD_PLACEHOLDER, "Search a card to add");
    assert_eq!(SEARCHING, "Searching…");
    assert_eq!(NO_RESULTS, "No results");
    assert_eq!(GROUP_BY, "Group");
    assert_eq!(BOARDS, "Boards");
    assert_eq!(SHOW, "Show");
    assert_eq!(
        (TOKENS, COMMAND_ZONE, ART),
        ("Tokens", "Command zone", "Art")
    );
    assert_eq!(NO_CARDS, "No cards");
    assert_eq!(
        (BACK, ADD, REMOVE, FILTER, UNDO, RESET_FILTER),
        ("Back", "Add", "Remove", "Filter", "Undo", "Reset filter")
    );
    assert_eq!(FILTER_ACTIVE, "Filter is active");
    assert_eq!(ALREADY_CHANGED, "Already changed");
    assert_eq!(MVP, "MVP");
    let labels: Vec<&str> = BOARD_CHIPS.into_iter().map(board_label).collect();
    assert_eq!(labels, ["Main", "Maybe", "Side"]);
    assert_eq!(added("Sol Ring"), "Added Sol Ring");
    assert_eq!(
        moved_to(8, "Mountain", Board::Maybeboard),
        "Moved 8 Mountain to the maybeboard"
    );
    assert_eq!(
        moved_to(1, "Sol Ring", Board::Sideboard),
        "Moved 1 Sol Ring to the sideboard"
    );
    assert_eq!(
        moved_to(2, "Forest", Board::Deck),
        "Moved 2 Forest to the mainboard"
    );
    assert_eq!(group_title("Creature", 4), "Creature (4)");
    assert_eq!(group_title("", 4), "(4)");
    assert_eq!(lands_title(36), "Lands (36)");
    assert_eq!(tokens_title(2), "Tokens (2)");
    assert_eq!(maybeboard_title(3), "Maybeboard (3)");
    assert_eq!(sideboard_title(1), "Sideboard (1)");
    assert_eq!(
        (TOKENS_KEY, LANDS_KEY, MAYBEBOARD_KEY, SIDEBOARD_KEY),
        ("Tokens", "Lands", "Maybeboard", "Sideboard")
    );
    assert_eq!(
        [
            Op::ChangeQuantity,
            Op::MoveBoard,
            Op::ToggleMvp,
            Op::ChangePrinting,
            Op::Undo,
            Op::QuickAddCard
        ]
        .map(Op::name),
        [
            "change_quantity",
            "move_board",
            "toggle_mvp",
            "change_printing",
            "undo",
            "quick_add_card"
        ]
    );
}

#[test]
fn remove_then_undo_keeps_the_star_quantity_board_printing_and_finish() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let starred_at: DateTime<Utc> = "2026-01-02T03:04:05Z".parse().unwrap();
    state.entries[0].deck_card.mvp_at = Some(starred_at);
    state.entries[0].deck_card.finish = CardFinish::Foil;
    let before = state.row(ring).unwrap();
    assert!(before.mvp);

    let removal = state.update(Action::ChangeQuantity {
        card_id: ring,
        delta: -before.quantity,
    });
    let [recorded] = undo_records(&removal).try_into().unwrap();
    assert!(state.row(ring).is_none());

    let effects = state.update(Action::Undo(Box::new(recorded)));
    let Some(Effect::CreateCard {
        ticket, request, ..
    }) = effects.last()
    else {
        panic!("undo re-creates the card: {effects:?}");
    };
    assert_eq!(
        request.mvp_at,
        Some(starred_at),
        "the create restores the star"
    );
    assert_eq!(request.quantity, before.quantity);
    assert_eq!(request.board, create_board_field(before.board));
    assert_eq!(request.finish, Some(CardFinish::Foil), "the same copy");
    assert_eq!(
        request.scryfall_data_id,
        ring.to_string(),
        "the same printing"
    );

    // The server keeps the star it was sent and answers with the row.
    let mut saved = state
        .entries
        .iter()
        .find(|e| e.card.scryfall_data.id == ring)
        .unwrap()
        .deck_card
        .clone();
    saved.mvp_at = Some(starred_at);
    let _ = state.update(Action::Created {
        ticket: *ticket,
        deck_card: Box::new(saved),
    });
    assert_eq!(state.row(ring), Some(before), "the row is back as it was");
}

/// A stack row as the tests compare it: the card's name, its copies and its kind.
type StackRow = (String, i32, RowKind);

/// Each stack's key, title and rows, for comparing against the List.
fn stacks_of(state: &State) -> Vec<(String, String, Vec<StackRow>)> {
    let live = blank();
    let display = state.display(&live);
    state
        .stack_groups(&display, &live)
        .into_iter()
        .map(|group| {
            let rows = group
                .rows
                .into_iter()
                .map(|row| (row.card.scryfall_data.name, row.qty, row.kind))
                .collect();
            (group.key, group.title, rows)
        })
        .collect()
}

#[test]
fn the_stacks_follow_the_lists_sections_with_their_fold_keys() {
    let (mut state, _) = loaded();
    let _ = state.update(Action::ToggleBoard(Board::Maybeboard));
    let _ = state.update(Action::ToggleBoard(Board::Sideboard));
    let stacks = stacks_of(&state);
    let main = RowKind::Main { mvp: false };
    assert_eq!(
        stacks,
        [
            (
                "Artifacts".to_owned(),
                group_title("Artifacts", 1),
                vec![("Sol Ring".to_owned(), 1, main)]
            ),
            (
                LANDS_KEY.to_owned(),
                lands_title(1),
                vec![("Forest".to_owned(), 1, main)]
            ),
            (
                MAYBEBOARD_KEY.to_owned(),
                maybeboard_title(1),
                vec![("Maybe".to_owned(), 1, RowKind::Board(Board::Maybeboard))]
            ),
            (
                SIDEBOARD_KEY.to_owned(),
                sideboard_title(1),
                vec![("Side".to_owned(), 1, RowKind::Board(Board::Sideboard))]
            ),
        ]
    );
}

#[test]
fn the_boards_stacks_count_copies_in_their_headings() {
    let (mut state, _) = loaded();
    let _ = state.update(Action::ToggleBoard(Board::Maybeboard));
    let _ = state.update(Action::ToggleBoard(Board::Sideboard));
    for entry in &mut state.entries {
        entry.deck_card.quantity = Quantity::new(3).unwrap();
    }
    let titles: Vec<String> = stacks_of(&state).into_iter().map(|(_, t, _)| t).collect();
    for title in ["Maybeboard (3)", "Sideboard (3)"] {
        assert!(titles.iter().any(|t| t == title), "{title}: {titles:?}");
    }
}

#[test]
fn a_board_shown_off_leaves_its_stacks_out() {
    let (mut state, _) = loaded();
    let _ = state.update(Action::ToggleBoard(Board::Maybeboard));
    let _ = state.update(Action::ToggleBoard(Board::Deck));
    let keys: Vec<String> = stacks_of(&state).into_iter().map(|(key, ..)| key).collect();
    assert_eq!(
        keys,
        [MAYBEBOARD_KEY],
        "Main off drops its groups and lands"
    );
}

#[test]
fn the_command_zone_stacks_first_with_its_slots() {
    let cards = library();
    let mut profile = deck_profile("D");
    profile.format = Some(Format::Oathbreaker);
    let (mut state, _, ticket, _) = loading(blank());
    let _ = state.update(Action::ProfileLoaded {
        ticket,
        profile: Box::new(profile.clone()),
    });
    let mut d = deck(profile, cards.clone());
    d.entries[0].deck_card.mvp_at = Some(Utc::now());
    let zone = Zone {
        commander: Some(cards[1].clone()),
        ..Zone::default()
    };
    let _ = state.update(Action::Loaded {
        ticket,
        deck: Box::new(d),
        zone: Box::new(zone),
    });
    let stacks = stacks_of(&state);
    let (key, title, rows) = stacks.first().cloned().unwrap();
    assert_eq!(key, Slot::Commander.group_key());
    assert_eq!(
        title,
        group_title(
            Slot::Commander.group_header(Some(Format::Oathbreaker), false),
            1
        )
    );
    assert_eq!(
        rows,
        [("Forest".to_owned(), 1, RowKind::Zone(Slot::Commander))]
    );
    let starred = stacks
        .iter()
        .flat_map(|(_, _, rows)| rows)
        .find(|(name, ..)| name == "Sol Ring")
        .map(|(_, _, kind)| *kind);
    assert_eq!(
        starred,
        Some(RowKind::Main { mvp: true }),
        "a main row carries its star"
    );

    let _ = state.update(Action::ToggleCommandZone);
    assert!(
        stacks_of(&state)
            .iter()
            .all(|(key, ..)| key != Slot::Commander.group_key()),
        "the zone hides with its chip"
    );
}

#[test]
fn tokens_stack_last_while_shown() {
    let (mut state, _, _, tokens_ticket) = loading(blank());
    let _ = state.update(Action::TokensLoaded {
        ticket: tokens_ticket,
        tokens: vec![card("Treasure")],
    });
    let _ = state.update(Action::ToggleTokens);
    let stacks = stacks_of(&state);
    assert_eq!(
        stacks.last().cloned(),
        Some((
            TOKENS_KEY.to_owned(),
            tokens_title(1),
            vec![("Treasure".to_owned(), 1, RowKind::Token)]
        ))
    );
}

#[test]
fn the_folds_read_as_one_set() {
    let (mut state, _) = loaded();
    let _ = state.update(Action::ToggleSection(LANDS_KEY.to_owned()));
    assert_eq!(
        state.collapsed(),
        &HashSet::from([LANDS_KEY.to_owned()]),
        "the Stacks view's headers fold from the same set as the List"
    );
}

/// Stars `card_id` and lands the server's reply, answering what the reply raised.
fn star_and_land(state: &mut State, card_id: Uuid, now: DateTime<Utc>) -> Vec<Effect> {
    let effects = state.update(Action::ToggleMvp { card_id, now });
    let Some(Effect::PatchCard { ticket, .. }) = effects.last() else {
        panic!("a toggle patches: {effects:?}");
    };
    let ticket = *ticket;
    let deck_card = state
        .entries
        .iter()
        .find(|e| e.card.scryfall_data.id == card_id)
        .unwrap()
        .deck_card
        .clone();
    state.update(Action::Patched {
        ticket,
        deck_card: Box::new(deck_card),
    })
}

#[test]
fn a_star_and_an_unstar_record_undo_once_the_server_takes_them() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let now = Utc::now();

    let starred = star_and_land(&mut state, ring, now);
    assert_eq!(
        undo_records(&starred),
        [UndoAction::MvpToggled {
            card_id: ring,
            card_name: "Sol Ring".to_owned(),
            before: None,
        }]
    );

    let landed = state.entries[0].deck_card.mvp_at;
    let unstarred = star_and_land(&mut state, ring, now);
    assert_eq!(
        undo_records(&unstarred),
        [UndoAction::MvpToggled {
            card_id: ring,
            card_name: "Sol Ring".to_owned(),
            before: landed,
        }]
    );

    let effects = state.update(Action::ToggleMvp { card_id: ring, now });
    let Some(Effect::PatchCard { ticket, .. }) = effects.last() else {
        panic!("a star patches");
    };
    let failed = state.update(Action::Failed { ticket: *ticket });
    assert!(
        undo_records(&effects).is_empty() && undo_records(&failed).is_empty(),
        "a refused star records nothing"
    );
}

#[test]
fn undo_unstars_a_star_without_recording() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    state.entries[0].deck_card.mvp_at = Some(Utc::now());

    let effects = state.update(Action::Undo(Box::new(UndoAction::MvpToggled {
        card_id: ring,
        card_name: "Sol Ring".to_owned(),
        before: None,
    })));
    assert!(!state.row(ring).unwrap().mvp);
    assert!(
        toasts(&effects).is_empty(),
        "the toast waits for the server"
    );
    let Some(Effect::PatchCard {
        ticket,
        request,
        op: Op::Undo,
        ..
    }) = effects.last()
    else {
        panic!("undo patches the star off: {effects:?}");
    };
    assert!(matches!(request.mvp, Patch::Set(Some(false))));
    let landed = state.update(Action::Patched {
        ticket: *ticket,
        deck_card: Box::new(state.entries[0].deck_card.clone()),
    });
    assert!(undo_records(&landed).is_empty(), "no ping-pong");
    assert_eq!(
        toasts(&landed),
        [(ToastKind::Info, "Unstarred Sol Ring".to_owned())]
    );
}

#[test]
fn undo_restars_an_unstar_at_its_old_star_time_and_rolls_back_on_failure() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let starred_at: DateTime<Utc> = "2026-01-02T03:04:05Z".parse().unwrap();

    let effects = state.update(Action::Undo(Box::new(UndoAction::MvpToggled {
        card_id: ring,
        card_name: "Sol Ring".to_owned(),
        before: Some(starred_at),
    })));
    assert_eq!(state.entries[0].deck_card.mvp_at, Some(starred_at));
    assert!(
        toasts(&effects).is_empty(),
        "the toast waits for the server"
    );
    let Some(Effect::PatchCard {
        ticket,
        request,
        op: Op::Undo,
        ..
    }) = effects.last()
    else {
        panic!("undo patches the star back: {effects:?}");
    };
    assert!(matches!(request.mvp, Patch::Set(Some(true))));
    let refused = state.update(Action::Failed { ticket: *ticket });
    assert_eq!(state.entries[0].deck_card.mvp_at, None);
    assert!(
        toasts(&refused).is_empty(),
        "a refused re-star raises no success toast; the client shows the refusal"
    );
}

#[test]
fn an_undone_restar_toasts_once_the_server_takes_it() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let effects = state.update(Action::Undo(Box::new(UndoAction::MvpToggled {
        card_id: ring,
        card_name: "Sol Ring".to_owned(),
        before: Some(Utc::now()),
    })));
    let Some(Effect::PatchCard { ticket, .. }) = effects.last() else {
        panic!("undo patches the star back: {effects:?}");
    };
    let landed = state.update(Action::Patched {
        ticket: *ticket,
        deck_card: Box::new(state.entries[0].deck_card.clone()),
    });
    assert_eq!(
        toasts(&landed),
        [(ToastKind::Info, "Starred Sol Ring".to_owned())]
    );
}

#[test]
fn undoing_an_unstar_with_three_mvps_starred_says_the_deck_is_full() {
    let mut cards = library();
    cards.extend(["Alpha", "Beta", "Gamma"].map(|name| typed(name, "Instant")));
    let (mut state, _) = loaded_with(cards.clone(), deck_profile("Deck"));
    let now = Utc::now();
    for entry in state.entries.iter_mut().skip(4) {
        entry.deck_card.mvp_at = Some(now);
    }

    let effects = state.update(Action::Undo(Box::new(UndoAction::MvpToggled {
        card_id: id(&cards[0]),
        card_name: "Sol Ring".to_owned(),
        before: Some(now),
    })));
    assert_eq!(
        toasts(&effects),
        [(ToastKind::Info, MVP_CAP_REACHED.to_owned())]
    );
    assert_eq!(effects.len(), 1, "no doomed request");
    assert_eq!(state.entries[0].deck_card.mvp_at, None);
}

#[test]
fn a_star_undo_the_deck_moved_past_says_already_changed() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    for action in [
        UndoAction::MvpToggled {
            card_id: Uuid::new_v4(),
            card_name: "Gone".to_owned(),
            before: None,
        },
        UndoAction::MvpToggled {
            card_id: ring,
            card_name: "Sol Ring".to_owned(),
            before: None,
        },
    ] {
        let effects = state.update(Action::Undo(Box::new(action)));
        assert_eq!(
            toasts(&effects),
            [(ToastKind::Info, ALREADY_CHANGED.to_owned())],
            "unstarred already, or gone"
        );
    }
}

/// A regular, priced printing of `of` at `usd`, released in `year`.
fn priced_printing(of: &Card, usd: &str, year: i32) -> Card {
    let mut c = card(&of.scryfall_data.name);
    c.scryfall_data.oracle_id = of.scryfall_data.oracle_id;
    c.scryfall_data.lang = "en".to_owned();
    c.scryfall_data.finishes = vec!["nonfoil".to_owned()];
    c.scryfall_data.layout = "normal".to_owned();
    c.scryfall_data.set_type = "expansion".to_owned();
    c.scryfall_data.border_color = "black".to_owned();
    c.scryfall_data.prices.usd = Some(usd.to_owned());
    c.scryfall_data.released_at = chrono::NaiveDate::from_ymd_opt(year, 1, 1).unwrap();
    c
}

#[test]
fn a_quick_add_lands_the_cheapest_regular_printing() {
    let (mut state, _) = loaded();
    let signet = card("Arcane Signet");
    let effects = state.update(Action::AddCard(Box::new(signet.clone())));
    let [Effect::FetchPrintings { ticket, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    let newest = priced_printing(&signet, "2.50", 2026);
    let cheapest = priced_printing(&signet, "0.30", 2018);
    let mut promo = priced_printing(&signet, "0.05", 2024);
    promo.scryfall_data.promo = true;
    let effects = state.update(Action::PrintingsLoaded {
        ticket: *ticket,
        printings: vec![newest, cheapest.clone(), promo],
    });
    let [
        Effect::CreateCard {
            ticket, request, ..
        },
    ] = effects.as_slice()
    else {
        panic!("{effects:?}");
    };
    assert_eq!(request.scryfall_data_id, id(&cheapest).to_string());
    let deck_card = deck(deck_profile("D"), vec![cheapest.clone()]).entries[0]
        .deck_card
        .clone();
    let _ = state.update(Action::Created {
        ticket: *ticket,
        deck_card: Box::new(deck_card),
    });
    assert!(
        state.row(id(&cheapest)).is_some(),
        "the row is that printing"
    );
}

#[test]
fn a_quick_add_whose_printings_fail_adds_the_pick() {
    let (mut state, _) = loaded();
    let signet = card("Arcane Signet");
    let effects = state.update(Action::AddCard(Box::new(signet.clone())));
    let [Effect::FetchPrintings { ticket, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    let effects = state.update(Action::Failed { ticket: *ticket });
    let [Effect::CreateCard { request, .. }] = effects.as_slice() else {
        panic!("the add still goes through: {effects:?}");
    };
    assert_eq!(request.scryfall_data_id, id(&signet).to_string());
}

#[test]
fn a_star_made_here_is_on_the_deck_the_next_open_starts_from() {
    let (mut state, cards) = loaded();
    let starred = id(&cards[0]);
    let _ = state.update(Action::ToggleMvp {
        card_id: starred,
        now: chrono::Utc::now(),
    });
    let held = state.deck().expect("a loaded screen hands its deck back");
    let star = |deck: &Deck| {
        deck.entries
            .iter()
            .find(|e| e.deck_card.scryfall_data_id == starred)
            .and_then(|e| e.deck_card.mvp_at)
    };
    assert!(star(&held).is_some(), "the held deck carries the star");

    // Closing and opening the Cards again starts a new screen on the held deck, with no fetch.
    let (mut reopened, _, ticket, _) = loading(blank());
    let _ = reopened.update(Action::ProfileLoaded {
        ticket,
        profile: Box::new(held.deck_profile.clone()),
    });
    let _ = reopened.update(Action::Loaded {
        ticket,
        deck: Box::new(held),
        zone: Box::default(),
    });
    let again = reopened.deck().expect("the reopened screen has the deck");
    assert!(
        star(&again).is_some(),
        "the star is still there on reopening"
    );
}

#[test]
fn the_deck_handed_back_counts_the_main_board_as_it_stands() {
    let (mut state, cards) = loaded();
    let before = state.deck().expect("loaded").deck_profile.card_count;
    let _ = state.update(Action::ChangeQuantity {
        card_id: id(&cards[0]),
        delta: 2,
    });
    let after = state.deck().expect("loaded").deck_profile.card_count;
    assert_eq!(after, before + 2, "the Profile's count follows the edit");
}

#[test]
fn a_search_for_a_card_the_deck_holds_says_so_instead_of_no_results() {
    let (mut state, _) = loaded();
    for query in ["Sol Ring", "sol ring", "sol r"] {
        let ticket = debounce(&state.update(Action::Type(query.to_owned())));
        let _ = state.update(Action::Debounced { ticket });
        let _ = state.update(Action::Searched {
            ticket,
            cards: Vec::new(),
        });
        assert_eq!(
            state.quick_add(),
            Some(QuickAddResults::InDeck("Sol Ring".to_owned())),
            "{query}"
        );
    }
    assert_eq!(
        already_in_deck("Sol Ring"),
        "Sol Ring is already in this deck"
    );

    let ticket = debounce(&state.update(Action::Type("Krenko".to_owned())));
    let _ = state.update(Action::Debounced { ticket });
    let _ = state.update(Action::Searched {
        ticket,
        cards: Vec::new(),
    });
    assert_eq!(state.quick_add(), Some(QuickAddResults::Empty));
}

#[test]
fn a_full_name_the_deck_holds_is_named_over_other_cards_matches() {
    let (mut state, _) = loaded();
    for (query, named) in [
        ("Sol Ring", Some("Sol Ring")),
        (" sol ring ", Some("Sol Ring")),
        ("sol r", None),
        ("Sol Ring Relic", None),
    ] {
        let ticket = debounce(&state.update(Action::Type(query.to_owned())));
        let _ = state.update(Action::Debounced { ticket });
        let _ = state.update(Action::Searched {
            ticket,
            cards: vec![card("Sol Ring Relic")],
        });
        assert_eq!(state.quick_add_named(), named, "{query:?}");
        assert!(
            matches!(state.quick_add(), Some(QuickAddResults::Found(_))),
            "the matches stay: {query:?}"
        );
    }
}

#[test]
fn quick_add_keeps_the_server_s_order() {
    let (mut state, _) = loaded();
    let ticket = debounce(&state.update(Action::Type("bolt".to_owned())));
    let _ = state.update(Action::Debounced { ticket });
    // The server's best match lifts a very popular word match ahead of the names that start
    // with the query.
    let _ = state.update(Action::Searched {
        ticket,
        cards: vec![card("Lightning Bolt"), card("Bolt Bend"), card("Boltwave")],
    });
    let Some(QuickAddResults::Found(found)) = state.quick_add() else {
        panic!("the reply shows");
    };
    let names: Vec<&str> = found
        .iter()
        .map(|c| c.scryfall_data.name.as_str())
        .collect();
    assert_eq!(names, ["Lightning Bolt", "Bolt Bend", "Boltwave"]);
}

#[test]
fn a_starred_card_moved_off_the_main_board_loses_its_star_and_undo_puts_it_back() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let starred_at: DateTime<Utc> = "2026-01-02T03:04:05Z".parse().unwrap();
    state.entries[0].deck_card.mvp_at = Some(starred_at);

    let effects = state.update(Action::MoveTo {
        card_id: ring,
        board: Board::Maybeboard,
    });
    let Some(Effect::PatchCard { ticket, .. }) = effects
        .iter()
        .find(|e| matches!(e, Effect::PatchCard { .. }))
    else {
        panic!("the move patches");
    };
    let mut moved = state.entries[0].deck_card.clone();
    moved.board = Board::Maybeboard;
    let landed = state.update(Action::Patched {
        ticket: *ticket,
        deck_card: Box::new(moved),
    });
    let [recorded] = undo_records(&landed).try_into().unwrap();
    assert_eq!(
        recorded,
        UndoAction::MovedBoard {
            card_id: ring,
            card_name: "Sol Ring".to_owned(),
            from: Board::Deck,
            starred: Some(starred_at),
        },
        "the entry keeps the star the move takes"
    );
    assert_eq!(
        state.entries[0].deck_card.mvp_at, None,
        "off the main board the card is unstarred, as the server has it"
    );

    let effects = state.update(Action::Undo(Box::new(recorded)));
    assert!(
        toasts(&effects).is_empty(),
        "the toast waits for the move to land: {effects:?}"
    );
    let Some(Effect::PatchCard {
        ticket, request, ..
    }) = effects
        .iter()
        .find(|e| matches!(e, Effect::PatchCard { .. }))
    else {
        panic!("undo moves it back: {effects:?}");
    };
    assert!(matches!(&request.board, Patch::Set(Some(b)) if b == "deck"));
    assert!(
        matches!(request.mvp, Patch::Unchanged),
        "the move back goes alone, so a refused star can't take it with it"
    );
    assert_eq!(state.row(ring).map(|r| r.board), Some(Board::Deck));
    let mut moved_back = state.entries[0].deck_card.clone();
    moved_back.mvp_at = None;
    let landed = state.update(Action::Patched {
        ticket: *ticket,
        deck_card: Box::new(moved_back),
    });
    assert_eq!(
        toasts(&landed),
        [(ToastKind::Info, "Sol Ring back to deck".to_owned())]
    );
    let Some(Effect::PatchCard {
        ticket: star_ticket,
        request: star,
        ..
    }) = landed
        .iter()
        .find(|e| matches!(e, Effect::PatchCard { .. }))
    else {
        panic!("once it's back, the star follows: {landed:?}");
    };
    assert!(matches!(star.mvp, Patch::Set(Some(true))));
    assert_eq!(state.entries[0].deck_card.mvp_at, Some(starred_at));

    // Another tab starred a third MVP meanwhile: the server refuses the star alone.
    let refused = state.update(Action::Failed {
        ticket: *star_ticket,
    });
    assert_eq!(
        state.row(ring).map(|r| r.board),
        Some(Board::Deck),
        "the move back stands"
    );
    assert_eq!(
        state.entries[0].deck_card.mvp_at, None,
        "unstarred, as the server has it"
    );
    assert!(
        toasts(&refused).is_empty(),
        "no success toast for the refused star; the client shows the server's refusal"
    );
}

#[test]
fn a_refused_move_back_raises_no_success_toast() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let effects = state.update(Action::Undo(Box::new(UndoAction::MovedBoard {
        card_id: ring,
        card_name: "Sol Ring".to_owned(),
        from: Board::Maybeboard,
        starred: None,
    })));
    let Some(Effect::PatchCard { ticket, .. }) = effects
        .iter()
        .find(|e| matches!(e, Effect::PatchCard { .. }))
    else {
        panic!("undo moves it: {effects:?}");
    };
    let failed = state.update(Action::Failed { ticket: *ticket });
    assert!(toasts(&effects).is_empty() && toasts(&failed).is_empty());
    assert_eq!(
        state.row(ring).map(|r| r.board),
        Some(Board::Deck),
        "it stays where it was"
    );
}

#[test]
fn undoing_the_move_of_a_starred_card_with_three_mvps_moves_it_back_unstarred() {
    let mut cards = library();
    cards.extend(["Alpha", "Beta", "Gamma"].map(|name| typed(name, "Instant")));
    let (mut state, _) = loaded_with(cards.clone(), deck_profile("Deck"));
    let now = Utc::now();
    for entry in state.entries.iter_mut().skip(4) {
        entry.deck_card.mvp_at = Some(now);
    }
    let effects = state.update(Action::Undo(Box::new(UndoAction::MovedBoard {
        card_id: id(&cards[0]),
        card_name: "Sol Ring".to_owned(),
        from: Board::Deck,
        starred: Some(now),
    })));
    let Some(Effect::PatchCard { request, .. }) = effects
        .iter()
        .find(|e| matches!(e, Effect::PatchCard { .. }))
    else {
        panic!("undo moves it back: {effects:?}");
    };
    assert!(
        matches!(request.mvp, Patch::Unchanged),
        "a fourth star would be refused with the move, so the move goes alone"
    );
}

/// The first write in `effects`, as its ticket.
fn write_ticket(effects: &[Effect]) -> Ticket {
    effects
        .iter()
        .find_map(|e| {
            if let Effect::PatchCard { ticket, .. }
            | Effect::DeleteCard { ticket, .. }
            | Effect::CreateCard { ticket, .. }
            | Effect::PatchProfile { ticket, .. } = e
            {
                Some(*ticket)
            } else {
                None
            }
        })
        .unwrap_or_else(|| panic!("no write in {effects:?}"))
}

#[test]
fn an_undo_whose_write_fails_goes_back_on_the_log() {
    for added in [true, false] {
        let (mut state, cards) = loaded();
        let ring = id(&cards[0]);
        let action = if added {
            UndoAction::Added {
                card_id: ring,
                card_name: "Sol Ring".to_owned(),
            }
        } else {
            UndoAction::MovedBoard {
                card_id: ring,
                card_name: "Sol Ring".to_owned(),
                from: Board::Maybeboard,
                starred: None,
            }
        };
        let effects = state.update(Action::Undo(Box::new(action.clone())));
        let failed = state.update(Action::Failed {
            ticket: write_ticket(&effects),
        });
        assert_eq!(
            undo_records(&failed),
            [action],
            "offline, the undo stays to try again: {failed:?}"
        );
    }

    // A quantity undo writes after its debounce; a failure there puts the entry back too.
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let entry = UndoAction::QuantityChanged {
        card_id: ring,
        card_name: "Sol Ring".to_owned(),
        net: -2,
        baseline: 3,
    };
    let effects = state.update(Action::Undo(Box::new(entry.clone())));
    let written = state.update(Action::Debounced {
        ticket: debounce(&effects),
    });
    let failed = state.update(Action::Failed {
        ticket: write_ticket(&written),
    });
    assert_eq!(undo_records(&failed), [entry]);
}

#[test]
fn an_undo_that_lands_stays_spent() {
    let (mut state, cards) = loaded();
    let effects = state.update(Action::Undo(Box::new(UndoAction::Added {
        card_id: id(&cards[0]),
        card_name: "Sol Ring".to_owned(),
    })));
    let ticket = write_ticket(&effects);
    let _ = state.update(Action::Deleted { ticket });
    let late = state.update(Action::Failed { ticket });
    assert!(
        undo_records(&late).is_empty(),
        "a landed undo never comes back"
    );
}

/// What lands the undo's first write in `effects`: the server's yes to that write.
fn landing(state: &State, effects: &[Effect]) -> Action {
    let deck_card = || Box::new(state.entries[0].deck_card.clone());
    match effects.iter().find(|e| {
        matches!(
            e,
            Effect::PatchCard { .. }
                | Effect::DeleteCard { .. }
                | Effect::CreateCard { .. }
                | Effect::PatchProfile { .. }
        )
    }) {
        Some(Effect::PatchCard { ticket, .. }) => Action::Patched {
            ticket: *ticket,
            deck_card: deck_card(),
        },
        Some(Effect::DeleteCard { ticket, .. }) => Action::Deleted { ticket: *ticket },
        Some(Effect::CreateCard { ticket, .. }) => Action::Created {
            ticket: *ticket,
            deck_card: deck_card(),
        },
        Some(Effect::PatchProfile { ticket, .. }) => Action::ProfilePatched { ticket: *ticket },
        _ => panic!("no write in {effects:?}"),
    }
}

/// The server's answer to the first write in `effects`: its yes when `lands`, else a failure.
fn answer(state: &State, effects: &[Effect], lands: bool) -> Action {
    if lands {
        landing(state, effects)
    } else {
        Action::Failed {
            ticket: write_ticket(effects),
        }
    }
}

/// Whether `effects` raise the toast `message`.
fn says(effects: &[Effect], message: &str) -> bool {
    toasts(effects).iter().any(|(_, t)| t == message)
}

#[test]
fn an_undo_toasts_only_once_its_write_lands() {
    let commander = card("Boss");
    for lands in [true, false] {
        for case in 0..3 {
            let (mut state, _, ticket, _) = loading(blank());
            let _ = state.update(Action::Loaded {
                ticket,
                deck: Box::new(deck(deck_profile("D"), vec![card("Sol Ring")])),
                zone: Box::new(Zone {
                    commander: Some(commander.clone()),
                    ..Zone::default()
                }),
            });
            let ring = ring_of(&state);
            let (message, action) = match case {
                0 => (
                    "Removed Sol Ring",
                    UndoAction::Added {
                        card_id: ring,
                        card_name: "Sol Ring".to_owned(),
                    },
                ),
                1 => (
                    "Sol Ring printing restored",
                    UndoAction::PrintingChanged {
                        old_card: Box::new(card("Sol Ring")),
                        old_finish: CardFinish::Nonfoil,
                        new_id: ring,
                    },
                ),
                _ => (
                    "Boss printing restored",
                    UndoAction::CommandZonePrintingChanged {
                        slot: Slot::Commander,
                        old_card: Box::new(card("Boss")),
                        new_id: id(&commander),
                    },
                ),
            };
            let effects = state.update(Action::Undo(Box::new(action)));
            assert!(
                toasts(&effects).is_empty(),
                "{message}: nothing is said before the server answers: {effects:?}"
            );
            let reply = answer(&state, &effects, lands);
            let after = state.update(reply);
            assert_eq!(says(&after, message), lands, "{message}: {after:?}");
        }
    }
}

#[test]
fn an_undone_removal_toasts_only_once_its_re_add_lands() {
    for lands in [true, false] {
        let (mut state, _) = loaded();
        let entry = state.entries[0].clone();
        let _ = state.update(Action::ChangeQuantity {
            card_id: ring_of(&state),
            delta: -1,
        });
        let effects = state.update(Action::Undo(Box::new(UndoAction::Removed {
            entry: Box::new(entry),
            baseline: 3,
        })));
        assert!(toasts(&effects).is_empty(), "{effects:?}");
        let reply = answer(&state, &effects, lands);
        assert_eq!(says(&state.update(reply), "Re-added Sol Ring"), lands);
    }
}

#[test]
fn a_quantity_undo_toasts_only_once_its_debounced_write_lands() {
    for lands in [true, false] {
        let (mut state, _) = loaded();
        let effects = state.update(Action::Undo(Box::new(UndoAction::QuantityChanged {
            card_id: ring_of(&state),
            card_name: "Sol Ring".to_owned(),
            net: -2,
            baseline: 3,
        })));
        assert!(toasts(&effects).is_empty(), "{effects:?}");
        let written = state.update(Action::Debounced {
            ticket: debounce(&effects),
        });
        assert!(toasts(&written).is_empty(), "{written:?}");
        let reply = answer(&state, &written, lands);
        assert_eq!(
            says(&state.update(reply), "Sol Ring back to \u{00d7}3"),
            lands
        );
    }
}

/// The first row's card.
fn ring_of(state: &State) -> Uuid {
    state.entries[0].card.scryfall_data.id
}

#[test]
fn a_quantity_undo_that_nets_to_no_write_still_says_so() {
    let (mut state, _) = loaded();
    let ring = ring_of(&state);
    let _ = state.update(Action::ChangeQuantity {
        card_id: ring,
        delta: 1,
    });
    let effects = state.update(Action::Undo(Box::new(UndoAction::QuantityChanged {
        card_id: ring,
        card_name: "Sol Ring".to_owned(),
        net: 1,
        baseline: 3,
    })));
    let written = state.update(Action::Debounced {
        ticket: debounce(&effects),
    });
    assert!(
        !written
            .iter()
            .any(|e| matches!(e, Effect::PatchCard { .. })),
        "the tap and its undo cancel out: {written:?}"
    );
    assert_eq!(
        toasts(&written),
        [(ToastKind::Info, "Sol Ring back to \u{00d7}3".to_owned())]
    );
}

/// Flags `card_id` (or unflags it) and lands the server's reply, answering what the reply raised.
fn flag_and_land(state: &mut State, card_id: Uuid) -> Vec<Effect> {
    let effects = state.update(Action::ToggleFlag { card_id });
    let Some(Effect::PatchCard {
        ticket, request, ..
    }) = effects.last()
    else {
        panic!("a flag patches: {effects:?}");
    };
    assert!(
        matches!(request.flagged, Patch::Set(Some(_))),
        "{request:?}"
    );
    let ticket = *ticket;
    let deck_card = state
        .entries
        .iter()
        .find(|e| e.card.scryfall_data.id == card_id)
        .unwrap()
        .deck_card
        .clone();
    state.update(Action::Patched {
        ticket,
        deck_card: Box::new(deck_card),
    })
}

#[test]
fn a_flag_shows_at_once_patches_and_rolls_back_on_failure() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let effects = state.update(Action::ToggleFlag { card_id: ring });
    let [
        Effect::Refilter,
        Effect::PatchCard {
            ticket, request, ..
        },
    ] = effects.as_slice()
    else {
        panic!("a flag patches: {effects:?}");
    };
    assert!(matches!(request.flagged, Patch::Set(Some(true))));
    assert!(matches!(request.mvp, Patch::Unchanged));
    assert!(
        state.entries[0].deck_card.flagged,
        "the flag shows before the server answers"
    );
    let _ = state.update(Action::Failed { ticket: *ticket });
    assert!(
        !state.entries[0].deck_card.flagged,
        "a refused flag comes back off"
    );
}

#[test]
fn a_flag_and_an_unflag_record_undo_once_the_server_takes_them() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    assert_eq!(
        undo_records(&flag_and_land(&mut state, ring)),
        [UndoAction::FlagToggled {
            card_id: ring,
            card_name: "Sol Ring".to_owned(),
            before: false,
        }]
    );
    assert_eq!(
        undo_records(&flag_and_land(&mut state, ring)),
        [UndoAction::FlagToggled {
            card_id: ring,
            card_name: "Sol Ring".to_owned(),
            before: true,
        }]
    );
    let effects = state.update(Action::ToggleFlag { card_id: ring });
    let Some(Effect::PatchCard { ticket, .. }) = effects.last() else {
        panic!("a flag patches");
    };
    let failed = state.update(Action::Failed { ticket: *ticket });
    assert!(
        undo_records(&effects).is_empty() && undo_records(&failed).is_empty(),
        "a refused flag records nothing"
    );
}

#[test]
fn undo_unflags_a_flag_and_its_toast_waits_for_the_server() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    state.entries[0].deck_card.flagged = true;
    let effects = state.update(Action::Undo(Box::new(UndoAction::FlagToggled {
        card_id: ring,
        card_name: "Sol Ring".to_owned(),
        before: false,
    })));
    assert!(!state.entries[0].deck_card.flagged);
    assert!(
        toasts(&effects).is_empty(),
        "the toast waits for the server"
    );
    let Some(Effect::PatchCard {
        ticket, request, ..
    }) = effects.last()
    else {
        panic!("undo patches: {effects:?}");
    };
    assert!(matches!(request.flagged, Patch::Set(Some(false))));
    let landed = state.update(Action::Patched {
        ticket: *ticket,
        deck_card: Box::new(state.entries[0].deck_card.clone()),
    });
    assert_eq!(
        toasts(&landed),
        [(ToastKind::Info, "Unflagged Sol Ring".to_owned())]
    );
    assert!(
        undo_records(&landed).is_empty(),
        "undo's own write records nothing"
    );
}

#[test]
fn an_undo_of_a_flag_that_already_changed_back_is_spent() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let effects = state.update(Action::Undo(Box::new(UndoAction::FlagToggled {
        card_id: ring,
        card_name: "Sol Ring".to_owned(),
        before: false,
    })));
    assert!(
        !effects
            .iter()
            .any(|e| matches!(e, Effect::PatchCard { .. })),
        "nothing to undo: the card is already unflagged: {effects:?}"
    );
}

#[test]
fn flagged_turns_itself_off_when_the_last_flag_goes_and_an_undo_leaves_it_off() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let _ = flag_and_land(&mut state, ring);
    let _ = state.update(Action::ToggleFlaggedOnly);
    assert!(state.flagged_only());

    let unflagged = flag_and_land(&mut state, ring);
    assert!(
        !state.flagged_only(),
        "with nothing flagged the deck shows again"
    );
    let undo = undo_records(&unflagged)
        .pop()
        .expect("the unflag records undo");
    let effects = state.update(Action::Undo(Box::new(undo)));
    let Some(Effect::PatchCard { ticket, .. }) = effects.last() else {
        panic!("undo patches: {effects:?}");
    };
    let _ = state.update(Action::Patched {
        ticket: *ticket,
        deck_card: Box::new(state.entries[0].deck_card.clone()),
    });
    assert!(
        state.entries[0].deck_card.flagged,
        "the undo flags it again"
    );
    assert!(!state.flagged_only(), "and leaves Flagged off");
}

#[test]
fn remove_then_undo_puts_the_flag_back_with_a_follow_up_patch() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    state.entries[0].deck_card.flagged = true;
    let before = state.row(ring).unwrap();
    let removal = state.update(Action::ChangeQuantity {
        card_id: ring,
        delta: -before.quantity,
    });
    let [recorded] = undo_records(&removal).try_into().unwrap();

    let effects = state.update(Action::Undo(Box::new(recorded)));
    let Some(Effect::CreateCard { ticket, .. }) = effects.last() else {
        panic!("undo re-creates the card: {effects:?}");
    };
    // The server creates the row unflagged; the reply asks it to flag the row again.
    let mut saved = state
        .entries
        .iter()
        .find(|e| e.card.scryfall_data.id == ring)
        .unwrap()
        .deck_card
        .clone();
    saved.flagged = false;
    let effects = state.update(Action::Created {
        ticket: *ticket,
        deck_card: Box::new(saved.clone()),
    });
    let [
        Effect::PatchCard {
            ticket: patch,
            card_id,
            request,
            ..
        },
    ] = patches(&effects).as_slice()
    else {
        panic!("one flag patch follows the re-create: {effects:?}");
    };
    assert_eq!(*card_id, ring);
    assert!(matches!(request.flagged, Patch::Set(Some(true))));
    assert!(
        matches!(request.quantity, Patch::Unchanged),
        "only the flag"
    );
    assert!(is_flagged(&state, ring), "flagged at once");

    saved.flagged = true;
    let _ = state.update(Action::Patched {
        ticket: *patch,
        deck_card: Box::new(saved),
    });
    assert_eq!(state.row(ring), Some(before), "the row is back as it was");
    assert!(is_flagged(&state, ring), "with its flag");
}

#[test]
fn a_flag_patch_the_server_refuses_leaves_the_restored_card_unflagged() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    state.entries[0].deck_card.flagged = true;
    let quantity = state.row(ring).unwrap().quantity;
    let removal = state.update(Action::ChangeQuantity {
        card_id: ring,
        delta: -quantity,
    });
    let [recorded] = undo_records(&removal).try_into().unwrap();
    let effects = state.update(Action::Undo(Box::new(recorded)));
    let Some(Effect::CreateCard { ticket, .. }) = effects.last() else {
        panic!("{effects:?}");
    };
    let mut saved = state.entries[0].deck_card.clone();
    saved.flagged = false;
    let effects = state.update(Action::Created {
        ticket: *ticket,
        deck_card: Box::new(saved),
    });
    let [Effect::PatchCard { ticket: patch, .. }] = patches(&effects).as_slice() else {
        panic!("{effects:?}");
    };
    let _ = state.update(Action::Failed { ticket: *patch });
    assert!(state.row(ring).is_some(), "the card stays restored");
    assert!(
        !is_flagged(&state, ring),
        "unflagged, as the server holds it"
    );
}

#[test]
fn undo_of_an_unflagged_remove_sends_no_flag_patch() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let quantity = state.row(ring).unwrap().quantity;
    let removal = state.update(Action::ChangeQuantity {
        card_id: ring,
        delta: -quantity,
    });
    let [recorded] = undo_records(&removal).try_into().unwrap();
    let effects = state.update(Action::Undo(Box::new(recorded)));
    let Some(Effect::CreateCard { ticket, .. }) = effects.last() else {
        panic!("{effects:?}");
    };
    let saved = state.entries[0].deck_card.clone();
    let effects = state.update(Action::Created {
        ticket: *ticket,
        deck_card: Box::new(saved),
    });
    assert!(patches(&effects).is_empty(), "{effects:?}");
}

/// Whether the deck's row for `card_id` is flagged.
fn is_flagged(state: &State, card_id: Uuid) -> bool {
    state
        .entries
        .iter()
        .any(|e| e.card.scryfall_data.id == card_id && e.deck_card.flagged)
}

/// The card patches among `effects`.
fn patches(effects: &[Effect]) -> Vec<&Effect> {
    effects
        .iter()
        .filter(|e| matches!(e, Effect::PatchCard { .. }))
        .collect()
}

#[test]
fn a_refused_write_says_what_did_not_happen() {
    assert_eq!(
        move_failed("Sol Ring", Board::Maybeboard),
        "Couldn't move Sol Ring to the maybeboard"
    );
    assert_eq!(star_failed("Sol Ring", true), "Couldn't star Sol Ring");
    assert_eq!(star_failed("Sol Ring", false), "Couldn't unstar Sol Ring");
    assert_eq!(flag_failed("Sol Ring", true), "Couldn't flag Sol Ring");
    assert_eq!(flag_failed("Sol Ring", false), "Couldn't unflag Sol Ring");
    assert_eq!(
        copies_failed("Sol Ring"),
        "Couldn't change Sol Ring's copies"
    );
}

#[test]
fn one_accented_letter_is_too_short_for_quick_add() {
    let (mut state, _) = loaded();
    let effects = state.update(Action::Type("é".to_owned()));
    assert!(effects.is_empty(), "one letter, two bytes: {effects:?}");
    assert!(state.quick_add().is_none());
}

/// Types `query`, lands `cards` as its results and picks the first; the add's own ticket.
fn quick_pick(state: &mut State, query: &str, cards: &[Card]) -> Ticket {
    let ticket = debounce(&state.update(Action::Type(query.to_owned())));
    let _ = state.update(Action::Debounced { ticket });
    let _ = state.update(Action::Searched {
        ticket,
        cards: cards.to_vec(),
    });
    let effects = state.update(Action::AddCard(Box::new(cards[0].clone())));
    let [Effect::FetchPrintings { ticket, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    let effects = state.update(Action::PrintingsLoaded {
        ticket: *ticket,
        printings: Vec::new(),
    });
    let [Effect::CreateCard { ticket, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    *ticket
}

#[test]
fn a_refused_quick_add_puts_the_card_back_in_the_results() {
    let (mut state, _) = loaded();
    let found = [card("Arcane Signet"), card("Arcane Denial")];
    let ticket = quick_pick(&mut state, "arc", &found);
    assert!(state.quick_add().is_none(), "the pick closes the results");
    let _ = state.update(Action::Failed { ticket });
    assert_eq!(state.quick_query(), "arc");
    assert_eq!(
        state.quick_add(),
        Some(QuickAddResults::Found(found.to_vec()))
    );
}

#[test]
fn a_refused_quick_add_leaves_a_newer_search_alone() {
    let (mut state, _) = loaded();
    let ticket = quick_pick(&mut state, "arc", &[card("Arcane Signet")]);
    let _ = state.update(Action::Type("s".to_owned()));
    let _ = state.update(Action::Failed { ticket });
    assert_eq!(state.quick_query(), "s");
    assert!(state.quick_add().is_none());

    let first = quick_pick(&mut state, "arc", &[card("Arcane Signet")]);
    let second = quick_pick(&mut state, "opt", &[card("Opt")]);
    let _ = state.update(Action::Failed { ticket: first });
    assert!(
        state.quick_add().is_none(),
        "a later pick closed its own search"
    );
    let _ = state.update(Action::Failed { ticket: second });
    assert_eq!(state.quick_query(), "opt");
}

#[test]
fn a_land_target_that_is_off_means_no_land_toast() {
    for off in [false, true] {
        let cards = vec![typed("Forest", "Basic Land — Forest")];
        let mut profile = deck_profile("D");
        profile.land_target = Some(2);
        if off {
            profile.targets_off = [zwipe_core::domain::deck::TargetKind::Lands]
                .into_iter()
                .collect();
        }
        let (mut state, _) = loaded_with(cards.clone(), profile);
        let effects = state.update(Action::ChangeQuantity {
            card_id: id(&cards[0]),
            delta: 1,
        });
        assert_eq!(toasts(&effects).is_empty(), off);
    }
}

#[test]
fn a_tap_below_one_raises_no_toast_and_keeps_its_undo() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let effects = state.update(Action::ChangeQuantity {
        card_id: ring,
        delta: -1,
    });
    assert!(state.row(ring).is_none(), "the row going says it");
    assert!(toasts(&effects).is_empty(), "{effects:?}");
    assert_eq!(undo_records(&effects).len(), 1, "Undo brings it back");
}

#[test]
fn a_change_that_lands_after_the_page_goes_only_settles_its_undo() {
    let ring = card("Sol Ring");
    let (mut state, _) = loaded_with(vec![ring.clone()], deck_profile("D"));
    let row = state.entries()[0].deck_card.clone();
    let effects = state.update(Action::MoveTo {
        card_id: id(&ring),
        board: Board::Maybeboard,
    });
    let Some(Effect::PatchCard { ticket, .. }) = effects.iter().find(|e| e.outlives_screen())
    else {
        panic!("the move itself is still sent: {effects:?}");
    };
    let ticket = *ticket;
    let kept: Vec<Effect> = state
        .update(Action::Patched {
            ticket,
            deck_card: Box::new(row),
        })
        .into_iter()
        .filter(Effect::outlives_screen)
        .collect();
    assert!(
        matches!(kept.as_slice(), [Effect::RecordUndo(_)]),
        "no toast, no redraw: {kept:?}"
    );
}

/// The oracle id each write among `effects` names.
fn named(effects: &[Effect]) -> Vec<Option<Uuid>> {
    effects
        .iter()
        .filter_map(|e| {
            if let Effect::CreateCard { card, .. }
            | Effect::PatchCard { card, .. }
            | Effect::DeleteCard { card, .. }
            | Effect::Flush { card, .. } = e
            {
                Some(*card)
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn the_writes_name_the_card_whatever_its_printing() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let oracle = state.entries()[0].deck_card.oracle_id;
    let mut log = Vec::new();

    let _ = state.update(Action::OpenPrintings {
        card: Box::new(cards[0].clone()),
        slot: None,
    });
    let printed = state.update(Action::PickPrinting(Box::new(card("Sol Ring"))));
    assert_eq!(named(&printed), [None], "a printing change: {printed:?}");

    let ticket = debounce(&tap(&mut state, &mut log, ring, 1));
    let count = state.update(Action::Debounced { ticket });
    let star = state.update(Action::ToggleMvp {
        card_id: ring,
        now: Utc::now(),
    });
    let moved = state.update(Action::MoveTo {
        card_id: ring,
        board: Board::Maybeboard,
    });
    let ticket = debounce(&tap(&mut state, &mut log, ring, -2));
    let deleted = state.update(Action::Debounced { ticket });
    let added_back = undo(&mut state, &mut log);
    let _ = tap(&mut state, &mut log, ring, -2);
    let left = state.update(Action::Leave);

    for (what, effects) in [
        ("a count", count),
        ("a star", star),
        ("a move", moved),
        ("a removal", deleted),
        ("a removal undone", added_back),
        ("a removal as the page is left", left),
    ] {
        assert_eq!(named(&effects), [Some(oracle)], "{what}: {effects:?}");
    }
}

/// The ticket of the one burst `effects` flush.
fn flushed(effects: &[Effect]) -> Ticket {
    let [Effect::Flush { ticket, .. }] = effects else {
        panic!("one burst is flushed: {effects:?}");
    };
    *ticket
}

#[test]
fn a_count_refused_after_leaving_takes_its_undo_entry_back() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let mut log = Vec::new();
    let _ = tap(&mut state, &mut log, ring, 1);
    assert_eq!(log.len(), 1);

    let ticket = flushed(&state.update(Action::Leave));
    let effects: Vec<Effect> = state
        .update(Action::Failed { ticket })
        .into_iter()
        .filter(Effect::outlives_screen)
        .collect();
    keep_log(&mut log, &effects);

    assert!(
        matches!(
            effects.as_slice(),
            [Effect::ForgetQuantityChange { card_id, net: 1, baseline: 1 }] if *card_id == ring
        ),
        "{effects:?}"
    );
    assert!(log.is_empty(), "{log:?}");
}

#[test]
fn an_undone_count_refused_after_leaving_puts_its_entry_back() {
    let (mut state, cards) = loaded();
    let ring = id(&cards[0]);
    let mut log = Vec::new();
    let ticket = debounce(&tap(&mut state, &mut log, ring, 1));
    land(&mut state, &mut log, ticket);
    let entry = log.clone();
    let _ = undo(&mut state, &mut log);
    assert!(log.is_empty(), "{log:?}");

    let ticket = flushed(&state.update(Action::Leave));
    let effects = state.update(Action::Failed { ticket });
    keep_log(&mut log, &effects);

    assert_eq!(log, entry);
}

#[test]
fn a_change_is_out_from_its_tap_until_its_write_lands() {
    let (mut state, cards) = loaded();
    assert!(!state.changes_out(), "nothing is changed yet");
    let effects = state.update(Action::ChangeQuantity {
        card_id: id(&cards[0]),
        delta: 1,
    });
    assert!(state.changes_out(), "the tap waits to be sent");
    let effects = state.update(Action::Debounced {
        ticket: debounce(&effects),
    });
    let [Effect::PatchCard { ticket, .. }] = effects.as_slice() else {
        panic!("the burst writes: {effects:?}");
    };
    assert!(state.changes_out(), "its write is out");
    let _ = state.update(Action::Failed { ticket: *ticket });
    assert!(!state.changes_out(), "a refused write is answered too");
}

#[test]
fn a_quick_add_is_a_change_out_from_its_pick_until_it_lands() {
    let (mut state, _) = loaded();
    let signet = card("Arcane Signet");
    let typed = debounce(&state.update(Action::Type("arc".to_owned())));
    let _ = state.update(Action::Debounced { ticket: typed });
    assert!(!state.changes_out(), "a search changes nothing");
    let effects = state.update(Action::AddCard(Box::new(signet.clone())));
    let [Effect::FetchPrintings { ticket, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert!(state.changes_out(), "the pick waits on its printings");
    let effects = state.update(Action::PrintingsLoaded {
        ticket: *ticket,
        printings: Vec::new(),
    });
    let [Effect::CreateCard { ticket, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert!(state.changes_out(), "its save is out");
    let deck_card = deck(deck_profile("D"), vec![signet]).entries[0]
        .deck_card
        .clone();
    let _ = state.update(Action::Created {
        ticket: *ticket,
        deck_card: Box::new(deck_card),
    });
    assert!(!state.changes_out(), "it landed");
}
