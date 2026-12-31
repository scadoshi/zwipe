use zwipe_core::domain::deck::{DeckOtherTag, Format, WarningAction};
use zwipe_core::domain::site::APP_BASE;

use super::*;
use crate::stores::undo::UndoAction;
use crate::test_support::{card, deck, deck_profile};
use crate::toast::{QUICK, ToastKind};

/// A state that has sent `Load` for `profile`'s deck, with the profile and deck tickets.
fn loading(profile: &DeckProfile) -> (State, Ticket, Ticket) {
    let mut state = State::for_owner("scotty".to_owned());
    let effects = state.update(Action::Load(profile.id));
    let [
        Effect::FetchProfile {
            ticket: profile_ticket,
            ..
        },
        Effect::FetchDeck {
            ticket: deck_ticket,
            ..
        },
        Effect::OfferHint(OneTimeHint::FirstDeck),
    ] = effects.as_slice()
    else {
        panic!("Load fetches and offers the hint: {effects:?}");
    };
    (state, *profile_ticket, *deck_ticket)
}

/// A state with `profile` and `built` loaded.
fn loaded(profile: &DeckProfile, built: Deck) -> State {
    let (mut state, profile_ticket, deck_ticket) = loading(profile);
    let _ = state.update(Action::ProfileLoaded {
        ticket: profile_ticket,
        profile: Box::new(profile.clone()),
    });
    let _ = state.update(Action::DeckLoaded {
        ticket: deck_ticket,
        deck: Box::new(built),
    });
    state
}

/// A deck named `name` holding one copy each of two cards.
fn two_cards(name: &str) -> (DeckProfile, Deck) {
    let profile = deck_profile(name);
    let built = deck(profile.clone(), vec![card("Sol Ring"), card("Opt")]);
    (profile, built)
}

/// The ticket of the one request `effects` sends.
fn ticket_of(effects: &[Effect]) -> Ticket {
    match effects {
        [
            Effect::SetQuantity { ticket, .. }
            | Effect::ClearCommander { ticket, .. }
            | Effect::RemoveCard { ticket, .. }
            | Effect::CloneDeck { ticket, .. }
            | Effect::ShareDeck { ticket, .. }
            | Effect::UnshareDeck { ticket, .. }
            | Effect::ClearSkips { ticket, .. }
            | Effect::DeleteDeck { ticket, .. },
        ] => *ticket,
        _ => panic!("not one request: {effects:?}"),
    }
}

fn info(text: &str) -> Effect {
    Effect::Toast(Toast::new(ToastKind::Info, text, QUICK))
}

/// The same, carried over to the next screen.
fn carried_info(text: &str) -> Effect {
    Effect::Toast(Toast::new(ToastKind::Info, text, QUICK).carried())
}

#[test]
fn a_new_state_is_loading_with_no_deck() {
    let state = State::new();
    assert_eq!(state.status(), Status::Loading);
    assert_eq!(state.deck_id(), None);
    assert!(state.deck_loading());
    assert_eq!(state.sections(), []);
    assert!(!state.stats_loading());
    assert_eq!(state.currency(), PriceCurrency::Usd);
    assert_eq!(state.clone_name(), "");
    assert_eq!(state.card_count(), 0);
    assert_eq!(state.buy_links(), None);
    assert_eq!(state.share_body(), SHARE_UNSHARED);
}

#[test]
fn nothing_acts_before_load() {
    let mut state = State::new();
    for action in [
        Action::Edit,
        Action::Cards,
        Action::AddCards,
        Action::More(MoreItem::ImportCards),
        Action::ClearCommander,
        Action::Share,
        Action::Delete,
    ] {
        assert_eq!(state.update(action.clone()), [], "{action:?}");
    }
    assert_eq!(
        state.update(Action::Back),
        [Effect::Navigate(Destination::Back)]
    );
}

#[test]
fn load_fetches_both_and_offers_the_hint_once_per_visit() {
    let (profile, _) = two_cards("Elves");
    let (mut state, _, _) = loading(&profile);
    assert_eq!(state.deck_id(), Some(profile.id));
    let effects = state.update(Action::Load(profile.id));
    assert!(
        matches!(
            effects.as_slice(),
            [Effect::FetchProfile { .. }, Effect::FetchDeck { .. }]
        ),
        "the hint came again: {effects:?}"
    );
}

#[test]
fn the_profile_lands_and_seeds_the_currency_and_share_link() {
    let mut profile = deck_profile("Budget");
    profile.price_target_currency = Some(PriceCurrency::Eur);
    profile.share_token = Some(Uuid::nil());
    let (mut state, ticket, _) = loading(&profile);
    let effects = state.update(Action::ProfileLoaded {
        ticket,
        profile: Box::new(profile.clone()),
    });
    assert_eq!(effects, []);
    assert_eq!(state.status(), Status::Loaded);
    assert_eq!(state.profile(), Some(&profile));
    assert_eq!(state.currency(), PriceCurrency::Eur);
    assert_eq!(state.share_token(), Some(Uuid::nil()));
    assert_eq!(state.share_body(), SHARE_SHARED);
    assert_eq!(
        state.share_url().as_deref(),
        Some(
            format!("{APP_BASE}/scotty/deck/budget/00000000-0000-0000-0000-000000000000").as_str()
        ),
        "the dialog shows the live link, owner and deck name first"
    );
    assert_eq!(state.clone_name(), "Budget (clone)");
    assert!(state.deck_loading(), "the deck is still out");
}

#[test]
fn the_currency_seeds_once_per_visit_and_then_follows_the_pick() {
    let mut profile = deck_profile("Budget");
    profile.price_target_currency = Some(PriceCurrency::Tix);
    let mut state = loaded(&profile, deck(profile.clone(), Vec::new()));
    let _ = state.update(Action::PickCurrency(PriceCurrency::Usd));
    assert_eq!(state.currency(), PriceCurrency::Usd);

    let effects = state.update(Action::Load(profile.id));
    let Some(Effect::FetchProfile { ticket, .. }) = effects.first() else {
        panic!("Load fetches the profile: {effects:?}");
    };
    let _ = state.update(Action::ProfileLoaded {
        ticket: *ticket,
        profile: Box::new(profile),
    });
    assert_eq!(
        state.currency(),
        PriceCurrency::Usd,
        "the pick snapped back"
    );
}

#[test]
fn a_commander_is_fetched_with_the_profile_and_lands() {
    let commander = card("Krenko, Mob Boss");
    let mut profile = deck_profile("Goblins");
    profile.commander_id = Some(commander.scryfall_data.id);
    let (mut state, ticket, _) = loading(&profile);
    let effects = state.update(Action::ProfileLoaded {
        ticket,
        profile: Box::new(profile),
    });
    let [Effect::FetchCommander { ticket, card: id }] = effects.as_slice() else {
        panic!("the commander is fetched: {effects:?}");
    };
    assert_eq!(*id, commander.scryfall_data.id);
    let _ = state.update(Action::CommanderLoaded {
        ticket: *ticket,
        card: Box::new(commander.clone()),
    });
    assert_eq!(state.commander(), Some(&commander));
}

#[test]
fn a_failed_commander_leaves_the_profile_shown() {
    let mut profile = deck_profile("Goblins");
    profile.commander_id = Some(Uuid::new_v4());
    let (mut state, ticket, _) = loading(&profile);
    let effects = state.update(Action::ProfileLoaded {
        ticket,
        profile: Box::new(profile),
    });
    let [Effect::FetchCommander { ticket, .. }] = effects.as_slice() else {
        panic!("the commander is fetched: {effects:?}");
    };
    assert_eq!(state.update(Action::Failed { ticket: *ticket }), []);
    assert_eq!(state.status(), Status::Loaded);
    assert_eq!(state.commander(), None);
}

#[test]
fn a_gone_deck_is_replaced_by_the_deck_list() {
    let (mut state, ticket, _) = loading(&deck_profile("Gone"));
    assert_eq!(
        state.update(Action::Gone { ticket }),
        [Effect::Replace(Destination::DeckList)]
    );
    assert_eq!(state.status(), Status::Failed);
}

#[test]
fn a_failed_profile_reads_could_not_load() {
    let profile = deck_profile("Gone");
    let (mut state, ticket, _) = loading(&profile);
    assert_eq!(state.update(Action::Failed { ticket }), []);
    assert_eq!(state.status(), Status::Failed);
    assert_eq!(state.sections(), []);
}

#[test]
fn retry_fetches_what_failed_from_its_skeleton() {
    let profile = deck_profile("Offline");
    let (mut state, profile_ticket, deck_ticket) = loading(&profile);
    assert_eq!(state.update(Action::Retry), [], "nothing failed yet");
    let _ = state.update(Action::Failed {
        ticket: profile_ticket,
    });
    let _ = state.update(Action::Failed {
        ticket: deck_ticket,
    });
    assert_eq!(state.status(), Status::Failed);

    let effects = state.update(Action::Retry);
    let [
        Effect::FetchProfile { ticket, .. },
        Effect::FetchDeck { .. },
    ] = effects.as_slice()
    else {
        panic!("both go again, with no second hint: {effects:?}");
    };
    let ticket = *ticket;
    assert_eq!(
        state.status(),
        Status::Loading,
        "the skeleton, not the error"
    );
    let _ = state.update(Action::ProfileLoaded {
        ticket,
        profile: Box::new(profile),
    });
    assert_eq!(state.status(), Status::Loaded);
    assert_eq!(
        state.update(Action::Retry),
        [],
        "a landed profile and a deck still out are left alone"
    );
}

#[test]
fn a_failed_deck_stops_loading_with_no_stats() {
    let (mut profile, _) = two_cards("Gone");
    profile.card_count = 2;
    let (mut state, profile_ticket, deck_ticket) = loading(&profile);
    let _ = state.update(Action::ProfileLoaded {
        ticket: profile_ticket,
        profile: Box::new(profile),
    });
    assert!(state.stats_loading());
    let _ = state.update(Action::Failed {
        ticket: deck_ticket,
    });
    assert!(!state.deck_loading());
    assert!(!state.stats_loading());
    assert_eq!(state.metrics(), None);
    assert_eq!(state.status(), Status::Loaded);
}

#[test]
fn a_failed_deck_beside_a_loaded_profile_says_so_until_retry() {
    let (mut profile, _) = two_cards("Gone");
    profile.card_count = 2;
    let (mut state, profile_ticket, deck_ticket) = loading(&profile);
    let _ = state.update(Action::ProfileLoaded {
        ticket: profile_ticket,
        profile: Box::new(profile),
    });
    assert!(!state.deck_failed(), "still out");
    let _ = state.update(Action::Failed {
        ticket: deck_ticket,
    });
    assert!(state.deck_failed());
    assert_eq!(state.status(), Status::Loaded, "the head stays");
    let effects = state.update(Action::Retry);
    assert!(
        matches!(effects.as_slice(), [Effect::FetchDeck { .. }]),
        "{effects:?}"
    );
    assert!(!state.deck_failed(), "back on its skeleton");
    assert!(state.deck_loading());
}

#[test]
fn a_late_reply_is_ignored() {
    let (profile, built) = two_cards("Elves");
    let (mut state, old_profile, old_deck) = loading(&profile);
    let _ = state.update(Action::Load(profile.id));
    let _ = state.update(Action::ProfileLoaded {
        ticket: old_profile,
        profile: Box::new(profile),
    });
    let _ = state.update(Action::DeckLoaded {
        ticket: old_deck,
        deck: Box::new(built),
    });
    assert_eq!(state.status(), Status::Loading);
    assert!(state.deck_loading());
    let _ = state.update(Action::Failed {
        ticket: old_profile,
    });
    assert_eq!(state.status(), Status::Loading, "a stale failure landed");
}

#[test]
fn a_late_commander_is_ignored() {
    let mut profile = deck_profile("Goblins");
    profile.commander_id = Some(Uuid::new_v4());
    let (mut state, ticket, _) = loading(&profile);
    let effects = state.update(Action::ProfileLoaded {
        ticket,
        profile: Box::new(profile.clone()),
    });
    let [Effect::FetchCommander { ticket: old, .. }] = effects.as_slice() else {
        panic!("the commander is fetched: {effects:?}");
    };
    let old = *old;
    let effects = state.update(Action::Load(profile.id));
    let Some(Effect::FetchProfile { ticket, .. }) = effects.first() else {
        panic!("Load fetches the profile: {effects:?}");
    };
    let _ = state.update(Action::ProfileLoaded {
        ticket: *ticket,
        profile: Box::new(profile),
    });
    let _ = state.update(Action::CommanderLoaded {
        ticket: old,
        card: Box::new(card("Stale")),
    });
    assert_eq!(state.commander(), None);
}

#[test]
fn a_reload_keeps_the_deck_shown_until_the_reply() {
    let (profile, built) = two_cards("Elves");
    let mut state = loaded(&profile, built);
    let _ = state.update(Action::Load(profile.id));
    assert_eq!(state.status(), Status::Loaded);
    assert!(!state.deck_loading());
    assert!(state.has_cards());
}

#[test]
fn the_deck_lands_with_metrics_and_stats_sections() {
    let (mut profile, built) = two_cards("Elves");
    profile.card_count = 2;
    let state = loaded(&profile, built);
    assert!(state.has_cards());
    assert_eq!(state.card_count(), 2);
    assert!(state.charted().is_some());
    assert_eq!(
        state.sections(),
        [
            Section::Targets,
            Section::Budget,
            Section::Cards,
            Section::Mana
        ],
        "several sections show at once"
    );
    assert!(!state.stats_loading());
    assert!(state.buy_links().is_some());
}

#[test]
fn an_empty_deck_shows_its_targets_alone_and_falls_back_to_the_profile_count() {
    let mut profile = deck_profile("Empty");
    profile.card_count = 3;
    let state = loaded(&profile, deck(profile.clone(), Vec::new()));
    assert_eq!(state.metrics(), None);
    assert!(!state.has_cards());
    assert_eq!(state.card_count(), 3);
    assert_eq!(state.sections(), [Section::Targets]);
}

#[test]
fn a_land_target_alone_leaves_the_skeleton_up() {
    let mut profile = deck_profile("Lands");
    profile.land_target = Some(36);
    profile.card_count = 1;
    let (mut state, ticket, _) = loading(&profile);
    let _ = state.update(Action::ProfileLoaded {
        ticket,
        profile: Box::new(profile),
    });
    assert_eq!(state.sections(), [], "Targets waits for the deck's counts");
    assert!(state.stats_loading());
}

#[test]
fn the_skeleton_waits_for_a_deck_that_could_have_stats() {
    let mut profile = deck_profile("Fresh");
    let (mut state, ticket, _) = loading(&profile);
    let _ = state.update(Action::ProfileLoaded {
        ticket,
        profile: Box::new(profile.clone()),
    });
    assert!(!state.stats_loading(), "an empty deck has no stats coming");

    profile.commander_id = Some(Uuid::new_v4());
    let (mut state, ticket, _) = loading(&profile);
    let _ = state.update(Action::ProfileLoaded {
        ticket,
        profile: Box::new(profile),
    });
    assert!(state.stats_loading());
}

#[test]
fn tags_and_warnings_show_with_their_badges() {
    let (mut profile, mut built) = two_cards("Tagged");
    profile.tags = vec!["tokens".to_owned()];
    profile.other_tags = vec![DeckOtherTag::Jank];
    built.warnings = vec![
        DeckWarning::new("deck has 2 cards, commander requires at least 100"),
        DeckWarning::with_card("Opt is banned", Uuid::new_v4()),
    ];
    let state = loaded(&profile, built);
    let sections = state.sections();
    assert!(sections.contains(&Section::Tags), "{sections:?}");
    assert_eq!(sections.last(), Some(&Section::Warnings));
    assert_eq!(state.badge(Section::Tags).as_deref(), Some("2"));
    assert_eq!(state.badge(Section::Warnings).as_deref(), Some("2"));
    assert_eq!(state.badge(Section::Budget), None);
    assert_eq!(state.warnings().len(), 2);
}

#[test]
fn unpriced_cards_are_a_warning() {
    let profile = deck_profile("Budget");
    let mut unpriced = card("Mystery Card");
    unpriced.scryfall_data.prices.usd = None;
    let state = loaded(
        &profile,
        deck(profile.clone(), vec![card("Sol Ring"), unpriced]),
    );
    let names: Vec<String> = state
        .unpriced_cards()
        .into_iter()
        .map(|c| c.scryfall_data.name)
        .collect();
    assert_eq!(names, ["Mystery Card"]);
    assert!(
        state.sections().contains(&Section::Warnings),
        "the deck has no other warning, and Warnings shows for the unpriced card"
    );
    assert_eq!(state.badge(Section::Warnings).as_deref(), Some("1"));
}

#[test]
fn the_action_bar_and_more_items_go_where_the_app_goes() {
    let (profile, built) = two_cards("Elves");
    let id = profile.id;
    let mut state = loaded(&profile, built);
    let cases = [
        (Action::Back, Effect::Navigate(Destination::Back)),
        (Action::Edit, Effect::Navigate(Destination::EditDeck(id))),
        (Action::Cards, Effect::Navigate(Destination::DeckCards(id))),
        (
            Action::AddCards,
            Effect::Navigate(Destination::AddCards(id)),
        ),
        (
            Action::More(MoreItem::ImportCards),
            Effect::OpenDrawer(Drawer::Import),
        ),
        (
            Action::More(MoreItem::ExportCards),
            Effect::OpenDrawer(Drawer::Export),
        ),
        (
            Action::More(MoreItem::CloneDeck),
            Effect::OpenDialog(Dialog::Clone),
        ),
        (
            Action::More(MoreItem::ShareDeck),
            Effect::OpenDialog(Dialog::Share),
        ),
        (
            Action::More(MoreItem::ClearSkips),
            Effect::OpenDialog(Dialog::ClearSkips),
        ),
        (
            Action::More(MoreItem::DeleteDeck),
            Effect::OpenDialog(Dialog::Delete),
        ),
    ];
    for (action, effect) in cases {
        assert_eq!(state.update(action.clone()), [effect], "{action:?}");
    }
}

#[test]
fn export_and_buy_wait_for_a_card() {
    let profile = deck_profile("Empty");
    let mut state = loaded(&profile, deck(profile.clone(), Vec::new()));
    for item in MoreItem::ALL {
        let off = matches!(item, MoreItem::ExportCards);
        assert_eq!(state.is_enabled(item), !off, "{item:?}");
    }
    assert_eq!(state.update(Action::More(MoreItem::ExportCards)), []);
    assert_eq!(state.buy_links(), None);
}

#[test]
fn buy_deck_offers_both_stores_with_the_deck_filled_in() {
    let (profile, built) = two_cards("Krenko");
    let state = loaded(&profile, built);
    let (tcg, ck) = state.buy_links().unwrap();
    assert_eq!(
        state.store_links(),
        Some(crate::buy::store_links(tcg, ck)),
        "TCGplayer then Card Kingdom, as every store dialog"
    );
    let empty = deck_profile("Empty");
    assert_eq!(
        loaded(&empty, deck(empty.clone(), Vec::new())).store_links(),
        None,
        "an empty deck has no cart"
    );
}

#[test]
fn buy_links_put_the_profiles_command_zone_first() {
    let (mut profile, built) = two_cards("Krenko");
    profile.commander_name = Some("Krenko, Mob Boss".to_owned());
    let state = loaded(&profile, built);
    let (tcg, ck) = state.buy_links().unwrap();
    assert_eq!(
        tcg,
        "https://www.tcgplayer.com/massentry?productline=Magic&c=1+Krenko%2C+Mob+Boss||1-91237||1-91237",
        "each card's printing by its TCGplayer product, the commander by name with no card loaded"
    );
    assert_eq!(
        ck,
        "https://www.cardkingdom.com/builder?c=1+Krenko%2C+Mob+Boss%0A1+Sol+Ring%0A1+Opt"
    );
}

#[test]
fn each_warning_offers_the_apps_buttons() {
    let card = Uuid::new_v4();
    let short = DeckWarning::new("deck has 60 cards, commander requires at least 100");
    assert_eq!(
        fix_buttons(&short),
        [
            ("Add cards".to_owned(), Action::AddCards),
            ("Import".to_owned(), Action::More(MoreItem::ImportCards)),
        ]
    );
    let copies = DeckWarning::with_action("Sol Ring exceeds", card, WarningAction::FixQuantity(1));
    assert_eq!(
        fix_buttons(&copies),
        [(
            "Fix to 1".to_owned(),
            Action::SetQuantity { card, quantity: 1 }
        )]
    );
    let commander = DeckWarning::with_action(
        "Opt is not a commander",
        card,
        WarningAction::ClearCommander,
    );
    assert_eq!(
        fix_buttons(&commander),
        [("Clear".to_owned(), Action::ClearCommander)]
    );
    let banned = DeckWarning::with_card("Opt is banned", card);
    assert_eq!(
        fix_buttons(&banned),
        [("Remove".to_owned(), Action::RemoveCard { card })]
    );
    assert_eq!(fix_buttons(&DeckWarning::new("40 lands")), []);
}

#[test]
fn a_quantity_fix_toasts_and_reloads_the_deck() {
    let (profile, built) = two_cards("Elves");
    let card = Uuid::new_v4();
    let mut state = loaded(&profile, built);
    let effects = state.update(Action::SetQuantity { card, quantity: 1 });
    assert_eq!(
        effects,
        [Effect::SetQuantity {
            ticket: ticket_of(&effects),
            deck_id: profile.id,
            card,
            quantity: 1
        }]
    );
    let effects = state.update(Action::QuantitySet {
        ticket: ticket_of(&effects),
    });
    assert!(
        matches!(
            effects.as_slice(),
            [toast, Effect::FetchDeck { deck_id, .. }]
                if *toast == info("Quantity set to 1") && *deck_id == profile.id
        ),
        "{effects:?}"
    );
    assert!(state.has_cards(), "the deck stays shown through the reload");
}

#[test]
fn clearing_the_commander_toasts_its_label_and_reloads_both() {
    let mut profile = deck_profile("Oath");
    profile.format = Some(Format::Oathbreaker);
    profile.commander_id = Some(Uuid::new_v4());
    let (mut state, ticket, _) = loading(&profile);
    let effects = state.update(Action::ProfileLoaded {
        ticket,
        profile: Box::new(profile),
    });
    let [Effect::FetchCommander { ticket, .. }] = effects.as_slice() else {
        panic!("the commander is fetched: {effects:?}");
    };
    let _ = state.update(Action::CommanderLoaded {
        ticket: *ticket,
        card: Box::new(card("Wrenn")),
    });
    let effects = state.update(Action::ClearCommander);
    let effects = state.update(Action::CommanderCleared {
        ticket: ticket_of(&effects),
    });
    assert!(
        matches!(
            effects.as_slice(),
            [toast, Effect::FetchProfile { .. }, Effect::FetchDeck { .. }]
                if *toast == info("Oathbreaker cleared")
        ),
        "{effects:?}"
    );
    assert_eq!(state.commander(), None);
}

#[test]
fn removing_a_card_toasts_and_reloads_the_deck() {
    let (profile, built) = two_cards("Elves");
    let mut state = loaded(&profile, built);
    let effects = state.update(Action::RemoveCard {
        card: Uuid::new_v4(),
    });
    let effects = state.update(Action::CardRemoved {
        ticket: ticket_of(&effects),
    });
    assert!(
        matches!(effects.as_slice(), [toast, Effect::FetchDeck { .. }] if *toast == info("Card removed")),
        "{effects:?}"
    );
}

#[test]
fn a_clone_toasts_the_typed_name_and_opens_the_copy() {
    let (profile, built) = two_cards("Elves");
    let mut state = loaded(&profile, built);
    assert_eq!(
        state.update(Action::Clone {
            name: "   ".to_owned()
        }),
        []
    );
    let effects = state.update(Action::Clone {
        name: "  Elves 2 ".to_owned(),
    });
    let (ticket, id) = clone_id(&effects);
    assert_eq!(
        effects,
        [Effect::CloneDeck {
            ticket,
            deck_id: profile.id,
            name: "Elves 2".to_owned(),
            id,
        }]
    );
    let copy = Uuid::new_v4();
    assert_eq!(
        state.update(Action::Cloned {
            ticket,
            deck_id: copy
        }),
        [
            carried_info("Cloned as \"Elves 2\""),
            Effect::Replace(Destination::Deck(copy))
        ]
    );
}

#[test]
fn sharing_copies_the_new_link_and_stopping_disables_it() {
    let (profile, built) = two_cards("Elves");
    let mut state = loaded(&profile, built);
    assert_eq!(state.update(Action::CopyLink), [], "no link to copy yet");

    let effects = state.update(Action::Share);
    let token = Uuid::new_v4();
    let copied = Effect::Copy {
        text: format!("{APP_BASE}/scotty/deck/elves/{token}"),
        done: Toast::new(ToastKind::Info, "Share link copied", QUICK).carried(),
    };
    assert_eq!(
        state.update(Action::Shared {
            ticket: ticket_of(&effects),
            token
        }),
        std::slice::from_ref(&copied)
    );
    assert_eq!(state.share_token(), Some(token));
    assert_eq!(state.update(Action::CopyLink), [copied]);

    let effects = state.update(Action::StopShare);
    assert_eq!(
        state.update(Action::Unshared {
            ticket: ticket_of(&effects)
        }),
        [info("Link disabled")]
    );
    assert_eq!(state.share_token(), None);
}

#[test]
fn a_second_share_before_the_first_lands_asks_once() {
    let (profile, built) = two_cards("Elves");
    let mut state = loaded(&profile, built);
    let first = state.update(Action::Share);
    assert_eq!(state.update(Action::Share), [], "one request is out");

    let token = Uuid::new_v4();
    let copied = state.update(Action::Shared {
        ticket: ticket_of(&first),
        token,
    });
    assert!(matches!(copied.as_slice(), [Effect::Copy { .. }]));
    assert_eq!(
        state.update(Action::Share),
        copied,
        "a button that still offers a link copies the one there is"
    );
}

#[test]
fn a_share_that_failed_can_be_asked_for_again() {
    let (profile, built) = two_cards("Elves");
    let mut state = loaded(&profile, built);
    let ticket = ticket_of(&state.update(Action::Share));
    assert_eq!(state.update(Action::Failed { ticket }), []);
    assert!(matches!(
        state.update(Action::Share).as_slice(),
        [Effect::ShareDeck { .. }]
    ));
}

#[test]
fn a_reload_while_a_link_is_being_made_waits_for_that_link() {
    let (profile, built) = two_cards("Elves");
    let mut state = loaded(&profile, built);
    let ticket = ticket_of(&state.update(Action::Share));
    let reload = state.update(Action::Load(profile.id));
    assert!(state.awaits(ticket));
    assert_eq!(state.update(Action::Share), [], "one request is out");

    let token = Uuid::from_u128(9);
    let copied = state.update(Action::Shared { ticket, token });
    assert!(matches!(copied.as_slice(), [Effect::Copy { .. }]));

    // The reload read the profile before the link was made.
    let read = reload
        .iter()
        .find_map(|e| {
            if let Effect::FetchProfile { ticket, .. } = e {
                Some(*ticket)
            } else {
                None
            }
        })
        .unwrap();
    let _ = state.update(Action::ProfileLoaded {
        ticket: read,
        profile: Box::new(profile),
    });
    assert_eq!(state.share_token(), Some(token));
    assert_eq!(state.update(Action::Share), copied);
}

#[test]
fn another_deck_opens_with_no_link_on_its_way() {
    let (profile, built) = two_cards("Elves");
    let mut state = loaded(&profile, built);
    let ticket = ticket_of(&state.update(Action::Share));
    let _ = state.update(Action::Load(Uuid::from_u128(1)));
    assert!(!state.awaits(ticket));
    assert!(matches!(
        state.update(Action::Share).as_slice(),
        [Effect::ShareDeck { .. }]
    ));
}

/// The deck's page opened again on the deck `state` keeps, its loads still out.
fn reopened(state: &State) -> State {
    let kept = state.deck_to_keep().unwrap();
    let (mut next, _, _) = loading(&kept.deck_profile);
    let _ = next.update(Action::Seeded {
        deck: Box::new(kept),
        commander: None,
    });
    next
}

#[test]
fn a_deck_reopened_after_its_link_was_made_offers_that_link() {
    let (profile, built) = two_cards("Elves");
    let mut state = loaded(&profile, built.clone());
    let ticket = ticket_of(&state.update(Action::Share));
    let token = Uuid::from_u128(9);
    let copied = state.update(Action::Shared { ticket, token });
    // The Cards hold the deck as it was before the link.
    let _ = state.update(Action::DeckEdited(Box::new(built)));

    let mut state = reopened(&state);
    assert_eq!(state.share_token(), Some(token));
    assert_eq!(
        state.update(Action::Share),
        copied,
        "a second request would end the link already sent"
    );
}

#[test]
fn a_deck_reopened_after_its_link_was_removed_has_none() {
    let (mut profile, mut built) = two_cards("Elves");
    profile.share_token = Some(Uuid::from_u128(9));
    built.deck_profile.share_token = profile.share_token;
    let mut state = loaded(&profile, built);
    let ticket = ticket_of(&state.update(Action::StopShare));
    let _ = state.update(Action::Unshared { ticket });
    assert_eq!(reopened(&state).share_token(), None);
}

#[test]
fn a_reopened_deck_takes_the_link_its_last_visit_asked_for() {
    let (profile, built) = two_cards("Elves");
    let token = Some(Uuid::from_u128(9));
    let mut state = reopened(&loaded(&profile, built));
    let _ = state.update(Action::LinkLanded {
        deck_id: Uuid::from_u128(1),
        token,
    });
    assert_eq!(state.share_token(), None, "another deck's link");
    let _ = state.update(Action::LinkLanded {
        deck_id: profile.id,
        token,
    });
    assert_eq!(state.share_token(), token);
}

#[test]
fn a_link_that_lands_during_a_deck_s_read_outlasts_it() {
    let (profile, _) = two_cards("Elves");
    let (mut state, read, _) = loading(&profile);
    let token = Some(Uuid::from_u128(9));
    let _ = state.update(Action::LinkLanded {
        deck_id: profile.id,
        token,
    });
    let _ = state.update(Action::ProfileLoaded {
        ticket: read,
        profile: Box::new(profile),
    });
    assert_eq!(state.share_token(), token);
}

#[test]
fn a_link_removed_during_a_deck_s_read_stays_removed() {
    let (mut profile, _) = two_cards("Elves");
    profile.share_token = Some(Uuid::from_u128(9));
    let (mut state, read, _) = loading(&profile);
    let _ = state.update(Action::LinkLanded {
        deck_id: profile.id,
        token: None,
    });
    let _ = state.update(Action::ProfileLoaded {
        ticket: read,
        profile: Box::new(profile),
    });
    assert_eq!(state.share_token(), None);
}

#[test]
fn a_deck_left_before_its_profile_is_read_keeps_the_link_it_loaded_with() {
    let (profile, mut built) = two_cards("Elves");
    built.deck_profile.share_token = Some(Uuid::from_u128(9));
    let (mut state, _, ticket) = loading(&profile);
    let _ = state.update(Action::DeckLoaded {
        ticket,
        deck: Box::new(built.clone()),
    });
    assert_eq!(state.deck_to_keep(), Some(built));
}

#[test]
fn clearing_skips_toasts() {
    let (profile, built) = two_cards("Elves");
    let mut state = loaded(&profile, built);
    let effects = state.update(Action::ClearSkips);
    assert_eq!(
        state.update(Action::SkipsCleared {
            ticket: ticket_of(&effects)
        }),
        [info("Skips cleared")]
    );
}

#[test]
fn a_delete_replaces_the_deck_with_the_list() {
    let (profile, built) = two_cards("Elves");
    let mut state = loaded(&profile, built);
    let effects = state.update(Action::Delete);
    assert_eq!(
        state.update(Action::Deleted {
            ticket: ticket_of(&effects)
        }),
        [Effect::Replace(Destination::DeckList)]
    );
}

#[test]
fn a_failed_request_lands_nothing_and_leaves_the_deck() {
    let (profile, built) = two_cards("Elves");
    let mut state = loaded(&profile, built);
    let effects = state.update(Action::Share);
    let ticket = ticket_of(&effects);
    assert_eq!(state.update(Action::Failed { ticket }), []);
    assert!(state.mutations.is_empty(), "the request still waits");
    assert!(state.has_cards());
    assert_eq!(
        state.update(Action::Shared {
            ticket,
            token: Uuid::new_v4()
        }),
        [],
        "a failed request landed"
    );
    assert_eq!(state.share_token(), None);
}

#[test]
fn a_reply_to_a_request_before_load_is_ignored() {
    let (profile, built) = two_cards("Elves");
    let mut state = loaded(&profile, built);
    let effects = state.update(Action::Delete);
    let _ = state.update(Action::Load(Uuid::new_v4()));
    assert_eq!(
        state.update(Action::Deleted {
            ticket: ticket_of(&effects)
        }),
        []
    );
}

#[test]
fn a_reply_answers_only_its_own_request() {
    let (profile, built) = two_cards("Elves");
    let mut state = loaded(&profile, built);
    let effects = state.update(Action::ClearSkips);
    assert_eq!(
        state.update(Action::Deleted {
            ticket: ticket_of(&effects)
        }),
        [],
        "a delete reply landed on a clear"
    );
}

#[test]
fn requests_in_flight_together_each_land() {
    let (profile, built) = two_cards("Elves");
    let mut state = loaded(&profile, built);
    let first = ticket_of(&state.update(Action::SetQuantity {
        card: Uuid::new_v4(),
        quantity: 1,
    }));
    let second = ticket_of(&state.update(Action::SetQuantity {
        card: Uuid::new_v4(),
        quantity: 2,
    }));
    let skips = ticket_of(&state.update(Action::ClearSkips));
    assert_eq!(
        state.update(Action::QuantitySet { ticket: second }).first(),
        Some(&info("Quantity set to 2"))
    );
    assert_eq!(
        state.update(Action::QuantitySet { ticket: first }).first(),
        Some(&info("Quantity set to 1"))
    );
    assert_eq!(
        state.update(Action::SkipsCleared { ticket: skips }),
        [info("Skips cleared")]
    );
}

#[test]
fn a_clone_name_is_judged_like_a_deck_name() {
    assert_eq!(clone_name_error("Krenko (clone)", None), None);
    assert_eq!(
        clone_name_error("  ", None).as_deref(),
        Some("Deck name is required")
    );
    let longest = "x".repeat(64);
    assert_eq!(clone_name_error(&longest, None), None);
    assert_eq!(
        clone_name_error(&format!("{longest}x"), None).as_deref(),
        Some("Deck names are 1 to 64 characters")
    );
    assert!(!can_clone(&format!("{longest}x"), None));
}

#[test]
fn a_name_the_server_turned_down_holds_save_until_it_changes() {
    let taken = Some("Krenko");
    assert_eq!(
        clone_name_error("Krenko", taken).as_deref(),
        Some("You already have a deck with that name")
    );
    assert_eq!(
        clone_name_error(" Krenko ", taken).as_deref(),
        Some("You already have a deck with that name"),
        "sent trimmed, so judged trimmed"
    );
    assert!(!can_clone("Krenko", taken));
    assert_eq!(clone_name_error("Krenko 2", taken), None);
    assert!(can_clone("Krenko 2", taken));
    assert_eq!(
        clone_name_error("", taken).as_deref(),
        Some("Deck name is required"),
        "the name's own check comes first"
    );
}

#[test]
fn the_delete_line_names_the_deck() {
    assert_eq!(
        delete_body(Some("Goblin Horde")),
        "Delete Goblin Horde? This can't be undone."
    );
    assert_eq!(delete_body(None), "Delete this deck? This can't be undone.");
}

#[test]
fn every_short_label_drops_the_deck_or_cards_word() {
    for item in MoreItem::ALL {
        let short = item.short_label();
        assert!(item.label().starts_with(short), "{item:?}: {short}");
        assert!(
            !short.ends_with(" deck") && !short.ends_with(" cards"),
            "{item:?}: {short}"
        );
    }
}

#[test]
fn a_quantity_fix_goes_on_the_decks_undo_log() {
    let (profile, mut built) = two_cards("Elves");
    let card = built.entries[0].deck_card.scryfall_data_id;
    built.entries[0].deck_card.quantity = zwipe_core::domain::deck::Quantity::new(3).unwrap();
    let mut state = loaded(&profile, built);
    let effects = state.update(Action::SetQuantity { card, quantity: 1 });
    let effects = state.update(Action::QuantitySet {
        ticket: ticket_of(&effects),
    });
    let recorded: Vec<_> = effects
        .iter()
        .filter_map(|e| {
            if let Effect::RecordUndo { deck_id, action } = e {
                Some((*deck_id, (**action).clone()))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        recorded,
        [(
            profile.id,
            UndoAction::QuantityChanged {
                card_id: card,
                card_name: "Sol Ring".to_owned(),
                net: -2,
                baseline: 3,
            }
        )],
        "Cards' Undo puts the three copies back"
    );
}

#[test]
fn a_removal_fix_goes_on_the_decks_undo_log() {
    let (profile, built) = two_cards("Elves");
    let card = built.entries[0].deck_card.scryfall_data_id;
    let undone = UndoAction::removal(&built.entries, card).unwrap();
    let mut state = loaded(&profile, built);
    let effects = state.update(Action::RemoveCard { card });
    let effects = state.update(Action::CardRemoved {
        ticket: ticket_of(&effects),
    });
    let recorded: Vec<_> = effects
        .iter()
        .filter_map(|e| {
            if let Effect::RecordUndo { deck_id, action } = e {
                Some((*deck_id, (**action).clone()))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        recorded,
        [(profile.id, undone)],
        "Cards' Undo puts the removed row back"
    );
}

#[test]
fn a_fix_after_an_edit_in_the_cards_records_the_copies_as_they_stand() {
    let (profile, built) = two_cards("Elves");
    let card = built.entries[0].deck_card.scryfall_data_id;
    let mut state = loaded(&profile, built.clone());
    // The Cards over the Profile raise Sol Ring to three copies and hand the deck back.
    let mut edited = built;
    edited.entries[0].deck_card.quantity = zwipe_core::domain::deck::Quantity::new(3).unwrap();
    let _ = state.update(Action::DeckEdited(Box::new(edited)));
    let effects = state.update(Action::SetQuantity { card, quantity: 1 });
    let effects = state.update(Action::QuantitySet {
        ticket: ticket_of(&effects),
    });
    let baselines: Vec<i32> = effects
        .iter()
        .filter_map(|e| {
            if let Effect::RecordUndo { action, .. } = e
                && let UndoAction::QuantityChanged { baseline, .. } = **action
            {
                Some(baseline)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        baselines,
        [3],
        "Undo puts back the three copies the Cards left"
    );
}

#[test]
fn an_edit_for_another_deck_changes_nothing() {
    let (profile, built) = two_cards("Elves");
    let mut state = loaded(&profile, built.clone());
    let (_, other) = two_cards("Goblins");
    let _ = state.update(Action::DeckEdited(Box::new(other)));
    assert_eq!(state.deck(), Some(&built));
}

#[test]
fn warnings_stay_for_the_visit_after_the_last_is_fixed() {
    let (profile, mut built) = two_cards("Elves");
    let card = built.entries[0].deck_card.scryfall_data_id;
    built.warnings = vec![DeckWarning::with_action(
        "Sol Ring exceeds",
        card,
        WarningAction::FixQuantity(1),
    )];
    let mut fixed = built.clone();
    let mut state = loaded(&profile, built);
    assert!(state.sections().contains(&Section::Warnings));

    let effects = state.update(Action::SetQuantity { card, quantity: 1 });
    let effects = state.update(Action::QuantitySet {
        ticket: ticket_of(&effects),
    });
    let Some(ticket) = effects.iter().find_map(|e| {
        if let Effect::FetchDeck { ticket, .. } = e {
            Some(ticket)
        } else {
            None
        }
    }) else {
        panic!("the fix reloads the deck: {effects:?}");
    };
    fixed.warnings.clear();
    let _ = state.update(Action::DeckLoaded {
        ticket: *ticket,
        deck: Box::new(fixed),
    });
    assert_eq!(
        state.warnings().len(),
        0,
        "the fix cleared the last warning"
    );
    assert!(
        state.sections().contains(&Section::Warnings),
        "the panel stays, saying {NO_WARNINGS_LEFT}"
    );
    assert_eq!(state.badge(Section::Warnings).as_deref(), Some("0"));

    let (clean, built) = two_cards("Clean");
    let mut other = loaded(&clean, built);
    assert!(
        !other.sections().contains(&Section::Warnings),
        "a deck that never warned shows no panel"
    );
    other = State::new();
    assert!(!other.sections().contains(&Section::Warnings));
}

#[test]
fn before_the_deck_lands_the_count_includes_the_command_zone_as_the_metrics_will() {
    let mut profile = deck_profile("Vampires");
    profile.card_count = 62;
    profile.commander_id = Some(Uuid::from_u128(1));
    profile.partner_commander_id = Some(Uuid::from_u128(2));
    let (mut state, ticket, _) = loading(&profile);
    let _ = state.update(Action::ProfileLoaded {
        ticket,
        profile: Box::new(profile),
    });
    assert_eq!(state.metrics(), None, "the deck has not landed");
    assert_eq!(
        state.card_count(),
        64,
        "the mainboard's 62, the commander and the partner"
    );
}

/// The ticket and copy id of `effects`' one clone.
fn clone_id(effects: &[Effect]) -> (Ticket, Uuid) {
    let [Effect::CloneDeck { ticket, id, .. }] = effects else {
        panic!("{effects:?}");
    };
    (*ticket, *id)
}

#[test]
fn a_clone_saved_again_after_a_failure_keeps_its_id_until_the_name_changes() {
    let (profile, built) = two_cards("Elves");
    let mut state = loaded(&profile, built);
    let clone = |name: &str| Action::Clone {
        name: name.to_owned(),
    };
    let (ticket, first) = clone_id(&state.update(clone("Elves 2")));
    let _ = state.update(Action::Failed { ticket });

    // The first may have landed: the same name goes again under the same id, and the server
    // answers the copy it made.
    let (ticket, again) = clone_id(&state.update(clone(" Elves 2 ")));
    assert_eq!(again, first, "the same name, the same id");
    let _ = state.update(Action::Failed { ticket });

    let (ticket, renamed) = clone_id(&state.update(clone("Elves 3")));
    assert_ne!(renamed, first, "a new name is a new copy");
    let _ = state.update(Action::Cloned {
        ticket,
        deck_id: renamed,
    });
    let (_, next) = clone_id(&state.update(clone("Elves 3")));
    assert_ne!(
        next, renamed,
        "a copy that went through lets the next be a new one"
    );
}

#[test]
fn a_seed_shows_the_deck_at_once_and_the_replies_replace_it() {
    let (profile, built) = two_cards("Elves");
    let (mut state, _, deck_ticket) = loading(&profile);
    let _ = state.update(Action::Seeded {
        deck: Box::new(built.clone()),
        commander: None,
    });
    assert_eq!(
        state.profile(),
        Some(&profile),
        "the head shows from the seed"
    );
    assert_eq!(state.deck(), Some(&built));
    assert!(!state.deck_loading());

    let mut fresh = built;
    fresh.entries.truncate(1);
    let _ = state.update(Action::DeckLoaded {
        ticket: deck_ticket,
        deck: Box::new(fresh.clone()),
    });
    assert_eq!(
        state.deck(),
        Some(&fresh),
        "the fetch still lands over the seed"
    );
}

#[test]
fn a_seed_before_load_shows_at_once_and_load_still_fetches() {
    let (profile, built) = two_cards("Elves");
    let mut state = State::for_owner("scotty".to_owned());
    let _ = state.update(Action::Seeded {
        deck: Box::new(built.clone()),
        commander: None,
    });
    assert_eq!(state.deck(), Some(&built));
    let effects = state.update(Action::Load(profile.id));
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::FetchDeck { .. })),
        "{effects:?}"
    );
    assert_eq!(state.deck(), Some(&built), "the seed shows until the reply");
}

#[test]
fn a_seed_for_another_deck_or_after_a_reply_changes_nothing() {
    let (profile, built) = two_cards("Elves");
    let (_, other) = two_cards("Goblins");
    let (mut state, _, _) = loading(&profile);
    let _ = state.update(Action::Seeded {
        deck: Box::new(other),
        commander: None,
    });
    assert_eq!(state.deck(), None, "another deck's seed is dropped");

    let mut state = loaded(&profile, built.clone());
    let mut older = built.clone();
    older.entries.truncate(1);
    let _ = state.update(Action::Seeded {
        deck: Box::new(older),
        commander: None,
    });
    assert_eq!(state.deck(), Some(&built), "a landed deck outranks a seed");
}

#[test]
fn a_refresh_that_fails_keeps_the_deck_shown_and_retry_fetches_it() {
    let (profile, built) = two_cards("Elves");
    let (mut state, profile_ticket, deck_ticket) = loading(&profile);
    let _ = state.update(Action::Seeded {
        deck: Box::new(built.clone()),
        commander: None,
    });
    for ticket in [profile_ticket, deck_ticket] {
        let _ = state.update(Action::Failed { ticket });
    }
    assert_eq!(state.status(), Status::Loaded);
    assert_eq!(state.profile(), Some(&profile));
    assert_eq!(state.deck(), Some(&built));

    let effects = state.update(Action::Retry);
    assert!(
        matches!(
            effects.as_slice(),
            [Effect::FetchProfile { .. }, Effect::FetchDeck { .. }]
        ),
        "{effects:?}"
    );
    assert_eq!(state.deck(), Some(&built), "shown while both are out");
}

/// Sends [`Action::Refresh`]; the ticket of the one read it makes.
fn refreshed(state: &mut State) -> Ticket {
    let effects = state.update(Action::Refresh);
    let [Effect::FetchDeck { ticket, .. }] = effects.as_slice() else {
        panic!("one read of the deck: {effects:?}");
    };
    *ticket
}

/// `built` with three copies of its first card, as the Cards hand an edit back.
fn three_of_the_first(built: &Deck) -> Deck {
    let mut edited = built.clone();
    edited.entries[0].deck_card.quantity = zwipe_core::domain::deck::Quantity::new(3).unwrap();
    edited
}

#[test]
fn a_deck_read_before_an_edit_never_replaces_it() {
    let (profile, built) = two_cards("Elves");
    let mut state = loaded(&profile, built.clone());
    let ticket = refreshed(&mut state);
    let edited = three_of_the_first(&built);
    let _ = state.update(Action::DeckEdited(Box::new(edited.clone())));
    let effects = state.update(Action::DeckLoaded {
        ticket,
        deck: Box::new(built.clone()),
    });
    assert_eq!(state.deck(), Some(&edited), "the edit stays");
    assert_eq!(effects, [Effect::DeckOvertaken]);

    // The read that follows has the edit, or shows it was refused.
    let ticket = refreshed(&mut state);
    let effects = state.update(Action::DeckLoaded {
        ticket,
        deck: Box::new(built.clone()),
    });
    assert_eq!(state.deck(), Some(&built), "the new read lands");
    assert_eq!(effects, []);
}

#[test]
fn a_refresh_reads_the_deck_again_and_keeps_a_request_out() {
    let (profile, built) = two_cards("Elves");
    let card = built.entries[0].deck_card.scryfall_data_id;
    let mut state = loaded(&profile, built.clone());
    let fix = ticket_of(&state.update(Action::SetQuantity { card, quantity: 1 }));
    let _ = refreshed(&mut state);
    assert_eq!(state.deck(), Some(&built), "shown while the read is out");
    let effects = state.update(Action::QuantitySet { ticket: fix });
    assert!(
        effects.iter().any(|e| matches!(e, Effect::Toast(_))),
        "the fix still lands: {effects:?}"
    );
}

#[test]
fn the_cards_own_first_load_is_no_edit() {
    let (profile, built) = two_cards("Elves");
    let (mut state, _, ticket) = loading(&profile);
    let _ = state.update(Action::DeckEdited(Box::new(built.clone())));
    assert_eq!(state.deck(), Some(&built), "shown as the Cards loaded it");
    let fresh = three_of_the_first(&built);
    let effects = state.update(Action::DeckLoaded {
        ticket,
        deck: Box::new(fresh.clone()),
    });
    assert_eq!(effects, []);
    assert_eq!(state.deck(), Some(&fresh), "its own read lands over it");
}
