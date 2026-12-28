use chrono::{Duration, TimeZone};
use zwipe_core::domain::user::{Email, Username};
use zwipe_core::http::contracts::changelog::HttpRelease;
use zwipe_core::http::contracts::suggestions::{
    HttpColorCards, HttpColorMap, HttpLastAdded, HttpMostUsed,
};

use super::*;
use crate::test_support::{card, deck_profile};
use crate::toast::ToastKind;

/// 12:34 UTC on a fixed day, mid-hour.
fn noon() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 10, 30, 12, 34, 0).unwrap()
}

fn figures(n: u64) -> Figures {
    Figures {
        decks_created: Some(n),
        searches: Some(n),
        cards_swiped: Some(n),
    }
}

fn held(n: u64, age: Age) -> CachedFigures {
    CachedFigures {
        figures: figures(n),
        age,
    }
}

fn user(verified: bool) -> Box<User> {
    let mut user = User::new(
        Uuid::nil(),
        Username::new("scotty").unwrap(),
        Email::new("me@zwipe.net").unwrap(),
    );
    user.email_verified_at = verified.then(Utc::now);
    Box::new(user)
}

/// A summary with `decks` decks and these cards per color, WUBRG.
fn summary(decks: u32, cards: [u32; 5], colorless: u32) -> HttpPlayStyleSummary {
    let colors = ["W", "U", "B", "R", "G"]
        .iter()
        .zip(cards)
        .map(|(color, cards)| HttpColorCards {
            color: (*color).to_owned(),
            cards,
        })
        .collect();
    HttpPlayStyleSummary {
        deck_count: decks,
        color_map: Some(HttpColorMap {
            colors,
            pairs: Vec::new(),
            colorless_cards: colorless,
        }),
    }
}

/// The featured card named `name`, fetched at noon.
fn flavor(name: &str) -> FlavorCard {
    FlavorCard::fetched(card(name), noon())
}

/// A deck named `name`, changed `minutes` past noon, led by `commander` when it has one.
fn deck(name: &str, minutes: i64, commander: Option<&Card>) -> DeckProfile {
    let mut profile = deck_profile(name);
    profile.updated_at = Some(
        noon()
            .checked_add_signed(Duration::minutes(minutes))
            .unwrap(),
    );
    profile.commander_id = commander.map(|c| c.scryfall_data.id);
    profile
}

/// A signed-in user's Home with nothing held, at noon.
fn cold() -> Cached {
    Cached {
        user: Some(Uuid::from_u128(7)),
        now: noon(),
        ..Cached::default()
    }
}

/// The newest set, Duskmourn, and one of its cards.
fn set_card() -> SetCard {
    SetCard {
        code: "dsk".to_owned(),
        name: "Duskmourn: House of Horror".to_owned(),
        card: card("Overlord of the Hauntwoods"),
    }
}

fn load(cached: Cached) -> (State, Vec<Effect>) {
    let mut state = State::new();
    let effects = state.update(Action::Load(Box::new(cached)));
    (state, effects)
}

/// The ticket of the first effect `pick` matches.
fn ticket_of(effects: &[Effect], pick: fn(&Effect) -> Option<Ticket>) -> Ticket {
    effects
        .iter()
        .find_map(pick)
        .unwrap_or_else(|| panic!("no such fetch in {effects:?}"))
}

fn user_ticket(e: &Effect) -> Option<Ticket> {
    if let Effect::FetchUser(t) = e {
        Some(*t)
    } else {
        None
    }
}

fn counts_ticket(e: &Effect) -> Option<Ticket> {
    if let Effect::FetchCounts(t) = e {
        Some(*t)
    } else {
        None
    }
}

fn my_counts_ticket(e: &Effect) -> Option<Ticket> {
    if let Effect::FetchMyCounts(t) = e {
        Some(*t)
    } else {
        None
    }
}

fn decks_ticket(e: &Effect) -> Option<Ticket> {
    if let Effect::FetchDecks(t) = e {
        Some(*t)
    } else {
        None
    }
}

fn flavor_ticket(e: &Effect) -> Option<Ticket> {
    if let Effect::FetchFlavor(t) = e {
        Some(*t)
    } else {
        None
    }
}

fn suggested_ticket(e: &Effect) -> Option<Ticket> {
    if let Effect::FetchSuggested(t) = e {
        Some(*t)
    } else {
        None
    }
}

fn maybe_ticket(e: &Effect) -> Option<Ticket> {
    if let Effect::FetchMaybeboard(t) = e {
        Some(*t)
    } else {
        None
    }
}

fn home_ticket(e: &Effect) -> Option<Ticket> {
    if let Effect::FetchHome(t) = e {
        Some(*t)
    } else {
        None
    }
}

/// The deck Home's last card was added to.
fn brews() -> Uuid {
    Uuid::from_u128(42)
}

/// A UTC date of December 2026, whose 7th and 14th are Mondays.
fn december(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
}

#[test]
fn whether_the_week_had_a_swipe_is_kept_once_it_arrives() {
    for (week, swiped) in [
        (Vec::new(), false),
        // Last Wednesday's.
        (vec![outcome_day(9, [1, 0, 0, 0])], false),
        (vec![outcome_day(14, [0, 1, 0, 0])], true),
    ] {
        let (mut state, effects) = load(cold());
        assert_eq!(state.kept_week(), None, "not here yet");
        let _ = state.update(Action::HomeLoaded {
            ticket: ticket_of(&effects, home_ticket),
            home: home_reply(week),
        });
        let kept = state.kept_week().expect("the week is here");
        assert_eq!(kept.swiped_by(december(16)), swiped);
        assert!(!kept.swiped_by(december(21)), "the next week's Monday");
    }
}

/// One day's outcomes as the server sends them.
fn outcome_day(day: u32, [added, skipped, maybed, removed]: [u64; 4]) -> HttpOutcomeDay {
    HttpOutcomeDay {
        day: december(day),
        outcomes: HttpSwipeOutcomes {
            added,
            skipped,
            maybed,
            removed,
        },
    }
}

/// Home's own reply on Wednesday the 16th: Sol Ring in three of four decks, Counterspell added last to Brews, and `week`.
fn home_reply(week: Vec<HttpOutcomeDay>) -> Box<HttpHome> {
    Box::new(HttpHome {
        through: december(16),
        week,
        most_used: Some(HttpMostUsed {
            card: card("Sol Ring"),
            decks: 3,
            of_decks: 4,
        }),
        last_added: Some(HttpLastAdded {
            card: card("Counterspell"),
            deck_id: brews(),
            deck_name: "Brews".to_owned(),
            added_at: noon(),
        }),
    })
}

fn set_ticket(e: &Effect) -> Option<Ticket> {
    if let Effect::FetchNewestSet(t) = e {
        Some(*t)
    } else {
        None
    }
}

fn commander_ticket(e: &Effect) -> Option<Ticket> {
    if let Effect::FetchCommander { ticket, .. } = e {
        Some(*ticket)
    } else {
        None
    }
}

/// Answers every fetch of a cold load: `decks`, then the last deck's commander when asked for, the top suggestion, the newest maybeboard entry, Home's own reply, the featured card and the newest set's card. Returns the effects of the last reply.
fn deal(
    state: &mut State,
    effects: &[Effect],
    decks: Vec<DeckProfile>,
    commander: Option<Card>,
) -> Vec<Effect> {
    let asked = state.update(Action::DecksLoaded {
        ticket: ticket_of(effects, decks_ticket),
        decks,
    });
    if let Some(ticket) = asked.iter().find_map(commander_ticket) {
        let _ = state.update(Action::CommanderLoaded {
            ticket,
            card: commander.map(Box::new),
        });
    }
    let _ = state.update(Action::SuggestedLoaded {
        ticket: ticket_of(effects, suggested_ticket),
        card: Some(Box::new(card("Atraxa, Praetors' Voice"))),
    });
    let _ = state.update(Action::MaybeboardLoaded {
        ticket: ticket_of(effects, maybe_ticket),
        card: Some(Box::new(card("Ezuri, Renegade Leader"))),
    });
    let _ = state.update(Action::HomeLoaded {
        ticket: ticket_of(effects, home_ticket),
        home: home_reply(Vec::new()),
    });
    let _ = state.update(Action::FlavorLoaded {
        ticket: ticket_of(effects, flavor_ticket),
        flavor: Box::new(flavor("Llanowar Elves")),
    });
    state.update(Action::NewestSetLoaded {
        ticket: ticket_of(effects, set_ticket),
        set: Some(Box::new(set_card())),
    })
}

/// Each dealt card's deck or set name, else its lifted label.
fn labels(hand: &Hand) -> Vec<String> {
    let Hand::Dealt { cards } = hand else {
        panic!("the hand is still loading");
    };
    cards
        .iter()
        .map(|c| {
            c.area
                .subject()
                .unwrap_or_else(|| c.area.label())
                .to_owned()
        })
        .collect()
}

#[test]
fn a_new_state_ghosts_everything_on_the_users_own_counts() {
    let state = State::new();
    assert_eq!(state.scope(), Scope::OnlyMe);
    assert_eq!(state.figures(), Figures::default());
    assert_eq!(state.play_style(), PlayStyle::Loading);
    assert_eq!(state.recent_decks(), RecentDecks::Loading);
    assert_eq!(state.hand(), Hand::Loading);
}

#[test]
fn a_cold_load_asks_for_everything_then_offers_the_hint() {
    let (state, effects) = load(Cached {
        scope: Scope::Everybody,
        ..cold()
    });
    let [
        Effect::FetchUser(_),
        Effect::FetchSettings,
        Effect::FetchCounts(_),
        Effect::FetchPlayStyle(_),
        Effect::FetchDecks(_),
        Effect::FetchSuggested(_),
        Effect::FetchMaybeboard(_),
        Effect::FetchHome(_),
        Effect::FetchNewestSet(_),
        Effect::FetchFlavor(_),
        Effect::OfferHint(OneTimeHint::FirstLogin),
    ] = effects.as_slice()
    else {
        panic!("a cold load: {effects:?}");
    };
    assert_eq!(state.figures(), Figures::default(), "the figures roll");
    assert_eq!(state.hand(), Hand::Loading);
}

#[test]
fn a_cold_load_on_you_asks_for_the_users_own_counts() {
    let (_, effects) = load(cold());
    assert!(effects.iter().any(|e| my_counts_ticket(e).is_some()));
}

#[test]
fn a_warm_load_draws_what_is_held_and_skips_fresh_copies() {
    let commander = card("Lathril, Blade of the Elves");
    let elves = deck("Elves", 5, Some(&commander));
    let (state, effects) = load(Cached {
        everybody: Some(held(3, Age::Fresh)),
        mine: Some(held(1, Age::Fresh)),
        play_style: Some(summary(2, [1, 0, 0, 0, 3], 0)),
        flavor: Some(flavor("Llanowar Elves")),
        decks: Some(vec![elves.clone()]),
        hand: Some(HeldHand {
            last_deck: Some(DeckCommander {
                deck_id: elves.id,
                deck_name: "Elves".to_owned(),
                card: commander,
            }),
            ..HeldHand::default()
        }),
        ..cold()
    });
    assert!(!effects.iter().any(|e| counts_ticket(e).is_some()));
    assert!(!effects.iter().any(|e| my_counts_ticket(e).is_some()));
    assert!(!effects.iter().any(|e| flavor_ticket(e).is_some()));
    assert_eq!(state.figures(), figures(1));
    assert_eq!(
        state.play_style(),
        PlayStyle::Colors {
            shares: ColorCounts {
                cards: [1, 0, 0, 0, 3],
                colorless: 0
            }
            .shares(),
            mostly: Some("Mostly green and white".to_owned()),
        }
    );
    assert_eq!(
        labels(&state.hand()),
        vec!["Elves".to_owned(), FEATURED.to_owned()],
        "the held hand shows while it is fetched again"
    );
}

#[test]
fn signed_out_home_asks_only_for_what_needs_no_session() {
    let (state, effects) = load(Cached {
        user: None,
        now: noon(),
        ..Cached::default()
    });
    let [
        Effect::FetchCounts(_),
        Effect::FetchNewestSet(_),
        Effect::FetchFlavor(_),
        Effect::OfferHint(OneTimeHint::FirstLogin),
    ] = effects.as_slice()
    else {
        panic!("signed out: {effects:?}");
    };
    assert_eq!(state.figures(), Figures::default());
}

#[test]
fn your_figures_are_zeros_behind_the_failure_until_they_load() {
    let (mut state, effects) = load(cold());
    let ticket = ticket_of(&effects, my_counts_ticket);
    let _ = state.update(Action::MyCountsFailed { ticket });
    assert_eq!(state.figures(), Figures::ZERO);
    let _ = state.update(Action::MyCountsLoaded {
        ticket,
        figures: figures(4),
    });
    assert_eq!(state.figures(), figures(4));
}

#[test]
fn picking_a_scope_saves_it_and_asks_for_counts_unless_fresh() {
    let (mut state, _) = load(cold());
    let picked = state.update(Action::PickScope {
        scope: Scope::Everybody,
        mine_fresh: true,
        everybody_fresh: false,
    });
    let [Effect::SaveScope(Scope::Everybody), Effect::FetchCounts(_)] = picked.as_slice() else {
        panic!("to All: {picked:?}");
    };
    assert!(
        state
            .update(Action::PickScope {
                scope: Scope::Everybody,
                mine_fresh: false,
                everybody_fresh: false,
            })
            .is_empty(),
        "picking the scope showing does nothing"
    );
    let back = state.update(Action::PickScope {
        scope: Scope::OnlyMe,
        mine_fresh: false,
        everybody_fresh: true,
    });
    let [Effect::SaveScope(Scope::OnlyMe), Effect::FetchMyCounts(_)] = back.as_slice() else {
        panic!("to You: {back:?}");
    };
}

#[test]
fn a_late_counts_reply_is_ignored() {
    let (mut state, effects) = load(Cached {
        scope: Scope::Everybody,
        ..cold()
    });
    let older = ticket_of(&effects, counts_ticket);
    let _ = state.update(Action::Load(Box::new(Cached {
        scope: Scope::Everybody,
        ..cold()
    })));
    let _ = state.update(Action::CountsLoaded {
        ticket: older,
        figures: figures(9),
    });
    assert_eq!(state.figures(), Figures::default());
}

#[test]
fn recent_decks_list_the_three_most_recently_changed() {
    let (mut state, effects) = load(cold());
    let decks: Vec<DeckProfile> = (0..6)
        .map(|n| deck(&format!("Deck {n}"), n, None))
        .collect();
    let _ = state.update(Action::DecksLoaded {
        ticket: ticket_of(&effects, decks_ticket),
        decks,
    });
    let RecentDecks::Loaded(latest) = state.recent_decks() else {
        panic!("loaded: {:?}", state.recent_decks());
    };
    let names: Vec<String> = latest.iter().map(|d| d.name.to_string()).collect();
    assert_eq!(names, ["Deck 5", "Deck 4", "Deck 3"]);
}

#[test]
fn recent_decks_say_when_there_are_none_or_they_failed() {
    let (mut state, effects) = load(cold());
    let ticket = ticket_of(&effects, decks_ticket);
    let _ = state.update(Action::DecksFailed { ticket });
    assert_eq!(state.recent_decks(), RecentDecks::Failed);
    let retry = state.update(Action::RetryDecks);
    let [Effect::FetchDecks(ticket)] = retry.as_slice() else {
        panic!("retry: {retry:?}");
    };
    assert_eq!(state.recent_decks(), RecentDecks::Loading);
    let _ = state.update(Action::DecksLoaded {
        ticket: *ticket,
        decks: Vec::new(),
    });
    assert_eq!(state.recent_decks(), RecentDecks::Empty);
}

#[test]
fn a_failed_refetch_still_deals_the_last_deck_from_the_decks_held() {
    let commander = card("Lathril, Blade of the Elves");
    let (mut state, effects) = load(Cached {
        decks: Some(vec![deck("Elves", 5, Some(&commander))]),
        ..cold()
    });
    let asked = state.update(Action::DecksFailed {
        ticket: ticket_of(&effects, decks_ticket),
    });
    let ticket = ticket_of(&asked, commander_ticket);
    let _ = state.update(Action::CommanderLoaded {
        ticket,
        card: Some(Box::new(commander)),
    });
    let _ = state.update(Action::SuggestedLoaded {
        ticket: ticket_of(&effects, suggested_ticket),
        card: None,
    });
    let _ = state.update(Action::MaybeboardLoaded {
        ticket: ticket_of(&effects, maybe_ticket),
        card: None,
    });
    let _ = state.update(Action::HomeLoaded {
        ticket: ticket_of(&effects, home_ticket),
        home: Box::new(HttpHome {
            through: december(16),
            week: Vec::new(),
            most_used: None,
            last_added: None,
        }),
    });
    let _ = state.update(Action::FlavorFailed {
        ticket: ticket_of(&effects, flavor_ticket),
    });
    let kept = state.update(Action::NewestSetLoaded {
        ticket: ticket_of(&effects, set_ticket),
        set: None,
    });
    assert!(matches!(kept.as_slice(), [Effect::KeepHand(_)]), "{kept:?}");
    assert_eq!(labels(&state.hand()), vec!["Elves".to_owned()]);
}

#[test]
fn the_colors_bar_draws_only_with_decks_and_cards() {
    let (mut state, effects) = load(cold());
    let ticket = effects
        .iter()
        .find_map(|e| {
            if let Effect::FetchPlayStyle(t) = e {
                Some(*t)
            } else {
                None
            }
        })
        .unwrap();
    let _ = state.update(Action::PlayStyleLoaded {
        ticket,
        summary: summary(0, [0; 5], 0),
    });
    assert_eq!(state.play_style(), PlayStyle::Empty);
    let _ = state.update(Action::PlayStyleLoaded {
        ticket,
        summary: summary(1, [0; 5], 4),
    });
    assert!(matches!(
        state.play_style(),
        PlayStyle::Colors { mostly: None, .. }
    ));
}

#[test]
fn the_hand_deals_one_card_per_area_in_order_once_every_card_settles() {
    let (mut state, effects) = load(cold());
    let commander = card("Lathril, Blade of the Elves");
    let elves = deck("Elves", 9, Some(&commander));
    let older = deck("Goblins", 1, Some(&card("Krenko, Mob Boss")));
    let kept = deal(
        &mut state,
        &effects,
        vec![older, elves.clone()],
        Some(commander),
    );
    let [Effect::KeepHand(held)] = kept.as_slice() else {
        panic!("the settled hand is kept: {kept:?}");
    };
    assert_eq!(
        held.last_deck.as_ref().map(|d| d.deck_id),
        Some(elves.id),
        "the most recently changed deck with a commander"
    );
    let hand = state.hand();
    assert_eq!(
        labels(&hand),
        vec![
            "Elves".to_owned(),
            SUGGESTED.to_owned(),
            LAST_MAYBE.to_owned(),
            MOST_USED.to_owned(),
            FEATURED.to_owned(),
            "Duskmourn: House of Horror".to_owned(),
            LAST_ADDED.to_owned(),
        ],
    );
    let Hand::Dealt { cards, .. } = hand else {
        panic!("dealt")
    };
    let featured_id = state
        .flavor
        .as_ref()
        .map(|f| f.card.scryfall_data.id)
        .unwrap();
    let destinations: Vec<Destination> = cards.iter().map(|c| c.destination.clone()).collect();
    assert_eq!(
        destinations,
        [
            Destination::Deck(elves.id),
            Destination::Commanders,
            Destination::CommanderMaybeboard,
            Destination::Playstyle,
            Destination::Card {
                slug: "llanowar-elves".to_owned(),
                id: featured_id,
            },
            Destination::Set("dsk".to_owned()),
            Destination::Deck(brews()),
        ]
    );
    let names: Vec<String> = cards.iter().map(HandCard::accessible_name).collect();
    assert_eq!(
        (
            names.get(3).map(String::as_str),
            names.last().map(String::as_str)
        ),
        (
            Some("Your most used card: Sol Ring"),
            Some("Last card added: Counterspell")
        ),
        "neither names a deck: the card's own name follows"
    );
    assert_eq!(
        cards.first().map(HandCard::accessible_name).as_deref(),
        Some("Last deck modified: Elves")
    );
}

#[test]
fn a_new_user_gets_only_the_cards_that_exist() {
    let (mut state, effects) = load(cold());
    let _ = deal(&mut state, &effects, Vec::new(), None);
    let hand = state.hand();
    let labels = labels(&hand);
    assert_eq!(hand.places(), labels.len(), "nothing past the cards");
    assert_eq!(
        labels.first().map(String::as_str),
        Some(SUGGESTED),
        "no last deck"
    );
}

#[test]
fn a_failed_part_leaves_its_card_out() {
    let (mut state, effects) = load(cold());
    let _ = deal(
        &mut state,
        &effects,
        vec![deck("No commander", 0, None)],
        None,
    );
    let _ = state.update(Action::SuggestedLoaded {
        ticket: ticket_of(&effects, suggested_ticket),
        card: None,
    });
    let labels = labels(&state.hand());
    assert!(!labels.iter().any(|l| l == SUGGESTED), "{labels:?}");
    assert!(!labels.iter().any(|l| l == "No commander"), "{labels:?}");
}

#[test]
fn the_held_commander_is_not_fetched_again_for_the_same_deck() {
    let commander = card("Lathril, Blade of the Elves");
    let elves = deck("Old name", 5, Some(&commander));
    let (mut state, effects) = load(Cached {
        hand: Some(HeldHand {
            last_deck: Some(DeckCommander {
                deck_id: elves.id,
                deck_name: "Old name".to_owned(),
                card: commander,
            }),
            ..HeldHand::default()
        }),
        flavor: Some(flavor("Llanowar Elves")),
        ..cold()
    });
    let mut renamed = deck("Elves", 5, None);
    renamed.id = elves.id;
    renamed.commander_id = elves.commander_id;
    let asked = state.update(Action::DecksLoaded {
        ticket: ticket_of(&effects, decks_ticket),
        decks: vec![renamed],
    });
    assert!(
        !asked.iter().any(|e| commander_ticket(e).is_some()),
        "{asked:?}"
    );
    let Hand::Dealt { cards, .. } = state.hand() else {
        panic!("held");
    };
    assert_eq!(
        cards.first().map(|c| c.area.clone()),
        Some(Area::LastDeck("Elves".to_owned()))
    );
}

#[test]
fn a_late_hand_reply_is_ignored() {
    let (mut state, effects) = load(cold());
    let older = ticket_of(&effects, suggested_ticket);
    let _ = state.update(Action::Load(Box::new(cold())));
    assert_eq!(
        state.update(Action::SuggestedLoaded {
            ticket: older,
            card: None,
        }),
        Vec::new()
    );
    assert_eq!(state.suggested, Slot::Waiting);
}

#[test]
fn the_fan_turns_and_drops_from_the_middle_out() {
    for count in 1..=7_usize {
        let poses: Vec<FanPose> = (0..count).map(|i| fan_pose(i, count)).collect();
        for (i, pose) in poses.iter().enumerate() {
            let mirror = fan_pose(count.saturating_sub(1).saturating_sub(i), count);
            assert!(
                (pose.turn_deg + mirror.turn_deg).abs() < 1e-9
                    && (pose.drop_rem - mirror.drop_rem).abs() < 1e-9,
                "symmetric: card {i} of {count}"
            );
            assert!(
                pose.turn_deg.abs() <= FAN_MAX_TURN_DEG + 1e-9,
                "turn bound: card {i} of {count}"
            );
            assert!(
                (0.0..=FAN_MAX_DROP_REM + 1e-9).contains(&pose.drop_rem),
                "drop bound: card {i} of {count}"
            );
        }
        for pair in poses.windows(2) {
            let [left, right] = pair else { continue };
            assert!(
                left.turn_deg < right.turn_deg,
                "turns rise left to right in {count}"
            );
        }
        let right_half: Vec<f64> = poses.iter().skip(count / 2).map(|p| p.drop_rem).collect();
        for pair in right_half.windows(2) {
            let [inner, outer] = pair else { continue };
            assert!(inner < outer, "drops grow outward in {count}");
        }
        assert_eq!(fan_pose(count, count), FanPose::default(), "past the hand");
    }
    assert_eq!(fan_pose(0, 1), FanPose::default(), "a lone card stands");
    let odd = fan_pose(3, 7);
    assert_eq!(odd, FanPose::default(), "the middle card stands");
}

#[test]
fn a_small_hand_keeps_its_step_and_a_big_one_reaches_the_bounds() {
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let four = fan_pose(3, 4);
    assert!(
        near(four.turn_deg, 10.5) && near(four.drop_rem, 1.44),
        "{four:?}"
    );
    for count in 5..=7_usize {
        let outer = fan_pose(count.saturating_sub(1), count);
        assert!(
            near(outer.turn_deg, FAN_MAX_TURN_DEG) && near(outer.drop_rem, FAN_MAX_DROP_REM),
            "{count}: {outer:?}"
        );
    }
}

#[test]
fn the_fan_steps_evenly_and_its_end_cards_reach_past_their_slots() {
    let near = |a: f64, b: f64| (a - b).abs() < 1e-4;
    assert!(near(fan_step(7), 4.0), "{}", fan_step(7));
    assert!(near(fan_step(2), 7.0), "{}", fan_step(2));
    assert!(near(fan_step(1), 0.0), "{}", fan_step(1));
    assert!(near(turned_overhang(0.0), 0.0));
    assert!(
        near(turned_overhang(12.0), 0.2788),
        "{}",
        turned_overhang(12.0)
    );
    assert!(near(turned_overhang(-12.0), turned_overhang(12.0)));
}

/// Where a point given from a card's bottom center (x right, y down, in px) lands once the card
/// turns `turn_deg` about its bottom center and that center stands at `at`.
fn posed(turn_deg: f64, at: (f64, f64), point: (f64, f64)) -> (f64, f64) {
    let (sin, cos) = turn_deg.to_radians().sin_cos();
    (
        at.0 + point.0 * cos - point.1 * sin,
        at.1 + point.0 * sin + point.1 * cos,
    )
}

#[test]
fn a_least_strip_clears_its_resting_chip_where_the_next_card_meets_it() {
    const ROOT: f64 = 16.0;
    for count in 2..=LOADING_PLACES {
        for card_rem in [TWO_ROW_LEAST_REM, TWO_ROW_MOST_REM, ONE_ROW_MOST_REM] {
            // Past a real label's ten characters, a least strip is wider than the most a strip
            // otherwise shows.
            for chars in 0..=20_usize {
                let labels = vec![chars; count];
                let w = card_rem * ROOT;
                let h = w * CARD_RATIO;
                let chip_w = count_f64(chars) * CHIP_FONT_REM * CHIP_CHAR_EM * ROOT
                    + 2.0 * CHIP_PAD_X_REM * ROOT
                    + 2.0 * CHIP_BORDER_PX;
                let chip_half = (CHIP_FONT_REM * CHIP_LINE_EM * ROOT
                    + 2.0 * CHIP_PAD_Y_REM * ROOT
                    + 2.0 * CHIP_BORDER_PX)
                    / 2.0;
                for index in 0..count.saturating_sub(1) {
                    let least = one_row_strip(index, &labels).unwrap();
                    // A hand with no width to spare draws the narrowest strips it ever does.
                    let strip = least.drawn(w, ROOT, 0.0);
                    assert!(
                        strip >= least.least(w, ROOT).min(w),
                        "card {index} of {count} at {card_rem}rem, {chars} characters: {strip}"
                    );
                    // A label wider than its card is cut to the card, so no strip clears it.
                    if least.least(w, ROOT) > w {
                        continue;
                    }
                    let card = fan_pose(index, count);
                    let next = fan_pose(index + 1, count);
                    // The chip's lower right corner, and the next card's left edge, foot to head,
                    // both posed with their turns and drops.
                    let corner = posed(
                        card.turn_deg,
                        (0.0, card.drop_rem * ROOT),
                        (-w / 2.0 + CHIP_INSET * w + chip_w, -h + chip_half),
                    );
                    let next_at = (strip, next.drop_rem * ROOT);
                    let foot = posed(next.turn_deg, next_at, (-w / 2.0, 0.0));
                    let head = posed(next.turn_deg, next_at, (-w / 2.0, -h));
                    let (ex, ey) = (head.0 - foot.0, head.1 - foot.1);
                    let (vx, vy) = (corner.0 - foot.0, corner.1 - foot.1);
                    let clear = (ey * vx - ex * vy) / ex.hypot(ey);
                    assert!(
                        clear > 2.0,
                        "card {index} of {count} at {card_rem}rem, {chars} characters: {clear:.2}px"
                    );
                }
            }
        }
    }
    assert_eq!(one_row_strip(6, &[4; 7]), None, "the last card shows whole");
    assert_eq!(one_row_strip(7, &[4; 7]), None, "past the hand");
}

#[test]
fn the_one_row_hand_counts_every_least_strip_the_last_card_and_both_turned_corners() {
    let labels = Hand::Loading.label_chars();
    let count = labels.len();
    let fit = one_row_fit(&labels);
    assert_eq!(fit.strips, count - 1);
    let (card_rem, root) = (12.0, 16.0);
    let w = card_rem * root;
    let strips: f64 = (0..count)
        .filter_map(|index| one_row_strip(index, &labels))
        .map(|strip| strip.least(w, root))
        .sum();
    let corners = 2.0 * turned_overhang(fan_pose(count - 1, count).turn_deg) * w;
    let width = fit.width(card_rem).at(root);
    assert!(
        (width - (strips + w + corners)).abs() < 1e-9,
        "{width} against {}",
        strips + w + corners
    );
    assert!(
        (fit.card(width, root) - w).abs() < 1e-9,
        "a row given its least width draws the cards it was sized for: {}",
        fit.card(width, root)
    );
    let lone = one_row_fit(&[10]);
    assert_eq!(lone.strips, 0);
    assert!(
        (lone.card(200.0, root) - 200.0).abs() < 1e-9,
        "a lone card takes the whole room: {}",
        lone.card(200.0, root)
    );
}

#[test]
fn more_cards_or_longer_labels_need_more_room_for_one_row() {
    let need = |labels: &[usize]| one_row_fit(labels).width(TWO_ROW_MOST_REM).at(16.0);
    for chars in [0, 4, 10] {
        for count in 1..LOADING_PLACES {
            assert!(
                need(&vec![chars; count + 1]) > need(&vec![chars; count]),
                "{count} cards of {chars} characters"
            );
        }
    }
    assert!(need(&[10; 7]) > need(&[4; 7]));
    // A page 1rem in from each side of the screen, and the hand's own 0.625rem side padding.
    let room = |screen: f64| screen - 2.0 * 16.0 - 2.0 * 10.0;
    let full = Hand::Loading.label_chars();
    assert!(need(&full) <= room(700.0), "{}", need(&full));
    assert!(need(&full) > room(600.0), "{}", need(&full));
}

#[test]
fn a_rem_and_px_length_resolves_at_a_root_size() {
    let length = RemPx { rem: 1.75, px: 3.0 };
    assert!((length.at(16.0) - 31.0).abs() < 1e-9);
    assert!((length.at(20.0) - 38.0).abs() < 1e-9);
}

#[test]
fn a_drawn_strip_takes_its_share_of_spare_width_between_its_least_and_three_fifths_of_a_card() {
    let (w, root) = (160.0, 16.0);
    let short = one_row_strip(0, &[3; 7]).unwrap();
    let least = short.least(w, root);
    assert!((short.drawn(w, root, 0.0) - least).abs() < 1e-9);
    assert!((short.drawn(w, root, 10.0) - (least + 10.0)).abs() < 1e-9);
    assert!((short.drawn(w, root, 500.0) - STRIP_MOST * w).abs() < 1e-9);
    let long = one_row_strip(0, &[14; 7]).unwrap();
    let least = long.least(w, root);
    assert!(least > STRIP_MOST * w && least < w, "{least}");
    assert!(
        (long.drawn(w, root, 500.0) - least).abs() < 1e-9,
        "a label too long for three fifths of a card keeps its least strip: {}",
        long.drawn(w, root, 500.0)
    );
    let huge = one_row_strip(0, &[40; 7]).unwrap();
    assert!((huge.drawn(w, root, 0.0) - w).abs() < 1e-9);
}

/// The room the one-row hand's cards have on a screen `screen` px wide: the page stands 1rem in
/// from each side, and the hand pads each side 0.625rem.
fn hand_room(screen: f64) -> f64 {
    screen - 2.0 * 16.0 - 2.0 * 10.0
}

fn chars(labels: &[&str]) -> Vec<usize> {
    labels.iter().map(|label| label.chars().count()).collect()
}

#[test]
fn a_hand_keeps_one_row_while_its_cards_there_are_no_narrower_than_two_rows_draw_them() {
    const ROOT: f64 = 16.0;
    let full = Hand::Loading.label_chars();
    for (screen, want) in [
        (1440.0, Rows::One),
        (900.0, Rows::One),
        (700.0, Rows::One),
        (600.0, Rows::Two),
        (390.0, Rows::Two),
    ] {
        assert_eq!(rows(&full, hand_room(screen), ROOT), want, "7 at {screen}");
    }
    let new_user = chars(&[FEATURED_SHORT, SET_SHORT, ""]);
    assert_eq!(rows(&new_user, hand_room(390.0), ROOT), Rows::One);
    assert_eq!(rows(&new_user, hand_room(320.0), ROOT), Rows::Two);
    let three = chars(&[COMMANDERS, FEATURED_SHORT, SET_SHORT]);
    assert_eq!(rows(&three, hand_room(380.0), ROOT), Rows::Two);
    assert_eq!(rows(&three, hand_room(420.0), ROOT), Rows::One);
    let pair = chars(&[FEATURED_SHORT, SET_SHORT]);
    assert_eq!(rows(&pair, hand_room(320.0), ROOT), Rows::One);
    // At every width, a hand that leaves one row had cards there narrower than two rows aim for,
    // and one that keeps it has cards no narrower than the narrowest two rows draw.
    for labels in [&full, &new_user, &three, &pair] {
        let bounds = two_row_bounds(labels.len());
        for screen in (320..=1440_u32).step_by(10).map(f64::from) {
            let room = hand_room(screen);
            let one = one_row_fit(labels).card(room, ROOT);
            let aim = bounds.card(room, ROOT);
            match rows(labels, room, ROOT) {
                Rows::One => assert!(
                    one >= aim && one >= bounds.least_rem * ROOT,
                    "{labels:?} at {screen}: {one} in one row, {aim} in two"
                ),
                Rows::Two | Rows::Split => {
                    assert!(one < aim, "{labels:?} at {screen}: {one}, {aim}");
                }
            }
        }
    }
}

#[test]
fn a_single_strip_keeps_the_widest_two_row_card_and_a_bigger_hand_takes_a_share_of_the_width() {
    const ROOT: f64 = 16.0;
    for count in 1..=TWO_ROW_LEN {
        let bounds = two_row_bounds(count);
        assert!(
            (bounds.least_rem - TWO_ROW_MOST_REM).abs() < 1e-9,
            "{count}"
        );
        assert!((bounds.card(hand_room(320.0), ROOT) - TWO_ROW_MOST_REM * ROOT).abs() < 1e-9);
    }
    let bounds = two_row_bounds(7);
    assert!((bounds.card(hand_room(390.0), ROOT) - TWO_ROW_LEAST_REM * ROOT).abs() < 1e-9);
    // A 600px screen's two-row hand is 580px wide inside its side padding.
    assert!((bounds.card(hand_room(600.0), ROOT) - TWO_ROW_SHARE * 580.0).abs() < 1e-9);
    assert!((bounds.card(hand_room(1440.0), ROOT) - TWO_ROW_MOST_REM * ROOT).abs() < 1e-9);
    const { assert!(TWO_ROW_FLOOR_REM < TWO_ROW_LEAST_REM) };
}

/// Every hand the seven places deal, each as its resting labels in the hand's order. A user with
/// no deck holds one of these too, from the places that need no deck.
fn every_hand() -> Vec<Vec<&'static str>> {
    let places = [
        DECK_SHORT,
        COMMANDERS,
        MAYBEBOARD,
        MOST_USED_SHORT,
        FEATURED_SHORT,
        SET_SHORT,
        LAST_ADDED_SHORT,
    ];
    (1..1_u32 << places.len())
        .map(|mask| {
            places
                .iter()
                .enumerate()
                .filter(|(index, _)| (mask >> index) & 1 == 1)
                .map(|(_, label)| *label)
                .collect()
        })
        .collect()
}

/// Why a resting label is cut in the layout [`rows`] picks for a hand of `labels` on a `screen`
/// px wide screen, or `None` when every label shows in full: a covered card's strip holds its
/// label once its row's labels leave the cards their least width, and every chip's words fit
/// inside its card's sides less the chip's inset and padding on each.
fn cut_label(labels: &[usize], screen: f64, root: f64) -> Option<String> {
    let width = hand_room(screen);
    let count = labels.len();
    let longest = count_f64(labels.iter().copied().max().unwrap_or(0));
    let layout = rows(labels, width, root);
    let two = match layout {
        Rows::One => {
            let fit = one_row_fit(labels).card(width, root);
            let least = two_row_bounds(count).least_rem * root;
            let card = fit.min(ONE_ROW_MOST_REM * root);
            let words = longest * CHIP_FONT_REM * CHIP_CHAR_EM * root;
            let inside = card * (1.0 - 2.0 * CHIP_INSET) - 2.0 * CHIP_PAD_X_REM * root;
            return (fit < least || words > inside)
                .then(|| format!("one row: {fit} of {least}, {words} in {inside}"));
        }
        Rows::Two => TwoRowHand::of(count),
        Rows::Split => TwoRowHand::split(count)?,
    };
    let card = two.card(labels, width, root);
    let words = longest * TWO_ROW_CHIP_FONT_REM * CHIP_CHAR_EM * root;
    // The two-row chip's inset and its padding are a quarter rem each.
    let inside = card - root;
    (!two.shows_labels(labels, width, root) || words > inside)
        .then(|| format!("{layout:?}: {card}px cards, {words} in {inside}"))
}

#[test]
fn no_resting_label_is_cut_in_any_hand_on_a_phone() {
    const ROOT: f64 = 16.0;
    let hands = every_hand();
    assert_eq!(hands.len(), 127);
    let cut: Vec<String> = hands
        .iter()
        .flat_map(|hand| [320.0, 360.0].map(|screen| (hand, screen)))
        .filter_map(|(hand, screen)| {
            cut_label(&chars(hand), screen, ROOT).map(|why| format!("{hand:?} at {screen}: {why}"))
        })
        .collect();
    assert!(cut.is_empty(), "{cut:#?}");
}

#[test]
fn a_single_strip_splits_into_balanced_rows_only_where_it_would_cut_a_label() {
    const ROOT: f64 = 16.0;
    let near = |a: f64, b: f64| (a - b).abs() < 0.05;
    let long = chars(&[COMMANDERS, MAYBEBOARD, FEATURED_SHORT, SET_SHORT]);
    let strip = TwoRowHand::of(4);
    let split = TwoRowHand::split(4).unwrap();
    for (screen, layout, card) in [
        (320.0, Rows::Split, 112.0),
        (360.0, Rows::Two, 101.8),
        (390.0, Rows::Two, 132.2),
        (430.0, Rows::Two, 160.0),
    ] {
        let room = hand_room(screen);
        assert_eq!(rows(&long, room, ROOT), layout, "{screen}");
        let drawn = if layout == Rows::Split { split } else { strip }.card(&long, room, ROOT);
        assert!(near(drawn, card), "{screen}: {drawn}");
    }
    // On a 320px screen the strip's labels leave its cards 61px, so it draws them at the floor
    // and cuts the labels.
    let narrow = hand_room(320.0);
    let left = strip.fits(&long).first().unwrap().card(narrow, ROOT);
    assert!(near(left, 61.36), "{left}");
    assert!(near(strip.card(&long, narrow, ROOT), 88.0));
    assert!(!strip.shows_labels(&long, narrow, ROOT));
    assert!(split.shows_labels(&long, narrow, ROOT));
    let short = chars(&[DECK_SHORT, COMMANDERS, FEATURED_SHORT, SET_SHORT]);
    for (screen, card) in [
        (320.0, 101.4),
        (360.0, 141.9),
        (390.0, 160.0),
        (430.0, 160.0),
    ] {
        let room = hand_room(screen);
        assert_eq!(rows(&short, room, ROOT), Rows::Two, "{screen}");
        let drawn = strip.card(&short, room, ROOT);
        assert!(near(drawn, card), "{screen}: {drawn}");
    }
    let three = chars(&[COMMANDERS, FEATURED_SHORT, SET_SHORT]);
    assert_eq!(rows(&three, narrow, ROOT), Rows::Two);
    assert!(near(TwoRowHand::of(3).card(&three, narrow, ROOT), 145.2));
    // A hand of three splits only past a 16px root: at 20px two ten-character labels leave a
    // 320px screen's strip under the floor.
    let wide_type = chars(&[COMMANDERS, MAYBEBOARD, SET_SHORT]);
    assert_eq!(rows(&wide_type, 320.0 - 3.25 * 20.0, 20.0), Rows::Split);
    assert_eq!(rows(&wide_type, narrow, ROOT), Rows::Two);
}

#[test]
fn a_split_never_draws_a_card_narrower_than_the_strip_it_replaces() {
    for hand in every_hand() {
        let labels = chars(&hand);
        let count = labels.len();
        let strip = TwoRowHand::of(count);
        for root in [16.0, 20.0, 24.0] {
            for screen in (300..=1440_u32).step_by(5).map(f64::from) {
                let room = screen - 3.25 * root;
                let layout = rows(&labels, room, root);
                let Some(split) = TwoRowHand::split(count) else {
                    assert_ne!(layout, Rows::Split, "{hand:?} at {screen}");
                    continue;
                };
                let fits = strip.shows_labels(&labels, room, root);
                match layout {
                    Rows::One => {}
                    Rows::Two => assert!(fits, "{hand:?} at {screen}, root {root}"),
                    Rows::Split => {
                        let before = strip.card(&labels, room, root);
                        let after = split.card(&labels, room, root);
                        assert!(
                            !fits && after >= before,
                            "{hand:?} at {screen}, root {root}: {before} then {after}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_split_hand_stands_its_larger_half_over_the_rest_and_gathers_as_two_rows() {
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    for count in [0, 1, 2, 5, 7, TWO_ROW_HAND] {
        assert_eq!(TwoRowHand::split(count), None, "{count}");
    }
    let places = |count: usize| -> Vec<(usize, usize, usize)> {
        let split = TwoRowHand::split(count).unwrap();
        (0..count)
            .map(|index| split.place(index).unwrap())
            .map(|place| (place.row, place.column, place.row_len))
            .collect()
    };
    assert_eq!(places(4), vec![(0, 0, 2), (0, 1, 2), (1, 0, 2), (1, 1, 2)]);
    assert_eq!(places(3), vec![(0, 0, 2), (0, 1, 2), (1, 0, 1)]);
    for count in [3, 4] {
        let split = TwoRowHand::split(count).unwrap();
        assert_eq!((split.top(), split.rows()), (2, 2), "{count}");
        assert_eq!(split.place(count), None, "past the hand");
        assert!(near(split.turn_step(), 5.6), "{}", split.turn_step());
        let first = split.place(0).unwrap();
        assert!(
            near(first.pose.turn_deg, -2.8) && near(first.pose.drop_rem, 0.048),
            "{first:?}"
        );
        assert!(first.covered() && !split.place(1).unwrap().covered());
        assert_eq!(split.gather_rows(0), Some(1));
        assert_eq!(split.gather_rows(1), Some(1));
        assert_eq!(split.gather_rows(2), Some(0));
        assert!(near(split.gather_head(1.3), 0.3));
        assert!(near(split.bounds().least_rem, TWO_ROW_LEAST_REM));
    }
    let lone = TwoRowHand::split(3).unwrap().place(2).unwrap();
    assert!(!lone.covered() && near(lone.pose.turn_deg, 0.0), "{lone:?}");
    assert_eq!(
        TwoRowHand::split(4).unwrap().labels(&[10, 10, 8, 3]),
        vec![
            RowLabels {
                strips: 1,
                chars: 10
            },
            RowLabels {
                strips: 1,
                chars: 8
            },
        ]
    );
    assert_eq!(
        TwoRowHand::split(3).unwrap().labels(&[10, 8, 3]),
        vec![
            RowLabels {
                strips: 1,
                chars: 10
            },
            RowLabels {
                strips: 0,
                chars: 0
            },
        ]
    );
    // The single strip keeps its own arrangement beside the split.
    assert_eq!(TwoRowHand::of(4).rows(), 1);
    assert_eq!(TwoRowHand::of(4).gather_rows(0), Some(0));
}

#[test]
fn a_two_row_hands_rows_count_their_strips_their_end_cards_and_both_turned_corners() {
    let near = |a: f64, b: f64| (a - b).abs() < 1e-3;
    let strip = TwoRowHand::of(4).fits(&[10, 10, 8, 3]);
    let [row] = strip[..] else {
        panic!("a single strip is one row: {strip:?}");
    };
    assert!(
        near(row.per_card, 0.9885) && near(row.fixed.rem, 13.941) && near(row.fixed.px, 16.293),
        "{row:?}"
    );
    let split = TwoRowHand::split(4).unwrap().fits(&[10, 10, 8, 3]);
    let [top, bottom] = split[..] else {
        panic!("a split is two rows: {split:?}");
    };
    assert!(
        near(top.per_card, 0.9990) && near(top.fixed.rem, 4.922) && near(top.fixed.px, 6.098),
        "{top:?}"
    );
    assert!(
        near(bottom.per_card, top.per_card) && near(bottom.fixed.rem, 4.097),
        "{bottom:?}"
    );
    // A 360px screen's two-row hand is 340px wide inside its side padding.
    assert!(near(
        row.card(hand_room(360.0), 16.0),
        (340.0 - row.fixed.at(16.0)) / row.per_card
    ));
}

/// A cold load answered by every source but `failed`, each with none to give but the featured
/// card, so the hand deals whatever failed.
fn answered_but(failed: &str) -> State {
    let (mut state, effects) = load(cold());
    let ticket = ticket_of(&effects, decks_ticket);
    let _ = state.update(if failed == "decks" {
        Action::DecksFailed { ticket }
    } else {
        Action::DecksLoaded {
            ticket,
            decks: Vec::new(),
        }
    });
    let ticket = ticket_of(&effects, suggested_ticket);
    let _ = state.update(if failed == "suggested" {
        Action::SuggestedFailed { ticket }
    } else {
        Action::SuggestedLoaded { ticket, card: None }
    });
    let ticket = ticket_of(&effects, maybe_ticket);
    let _ = state.update(if failed == "maybe" {
        Action::MaybeboardFailed { ticket }
    } else {
        Action::MaybeboardLoaded { ticket, card: None }
    });
    let ticket = ticket_of(&effects, set_ticket);
    let _ = state.update(if failed == "set" {
        Action::NewestSetFailed { ticket }
    } else {
        Action::NewestSetLoaded { ticket, set: None }
    });
    let ticket = ticket_of(&effects, flavor_ticket);
    let _ = state.update(if failed == "flavor" {
        Action::FlavorFailed { ticket }
    } else {
        Action::FlavorLoaded {
            ticket,
            flavor: Box::new(flavor("Llanowar Elves")),
        }
    });
    let ticket = ticket_of(&effects, home_ticket);
    let _ = state.update(if failed == "home" {
        Action::HomeFailed { ticket }
    } else {
        Action::HomeLoaded {
            ticket,
            home: home_reply(Vec::new()),
        }
    });
    state
}

#[test]
fn a_hand_is_remembered_once_every_source_has_answered_even_with_none_to_give() {
    let (state, _) = load(cold());
    assert_eq!(state.dealt_places(), None, "nothing has answered");
    let state = answered_but("");
    let hand = state.hand();
    assert!(matches!(hand, Hand::Dealt { .. }), "{hand:?}");
    assert_eq!(state.dealt_places(), Some(hand.label_chars()));
}

#[test]
fn a_hand_short_of_a_failed_source_is_not_remembered() {
    for failed in ["decks", "suggested", "maybe", "set", "flavor", "home"] {
        let state = answered_but(failed);
        let hand = state.hand();
        assert!(matches!(hand, Hand::Dealt { .. }), "{failed}: {hand:?}");
        assert_eq!(state.dealt_places(), None, "{failed} failed");
    }
}

#[test]
fn a_failed_commander_fetch_keeps_the_hand_from_being_remembered() {
    let commander = card("Lathril, Blade of the Elves");
    let decks = vec![deck("Elves", 5, Some(&commander))];
    let (mut state, effects) = load(cold());
    let _ = deal(&mut state, &effects, decks.clone(), None);
    assert!(matches!(state.hand(), Hand::Dealt { .. }));
    assert_eq!(state.dealt_places(), None, "the commander never came");
    let (mut state, effects) = load(cold());
    let _ = deal(&mut state, &effects, decks, Some(commander));
    assert_eq!(state.dealt_places(), Some(state.hand().label_chars()));
}

#[test]
fn a_hand_held_from_an_earlier_visit_is_not_remembered_until_this_visit_answers() {
    let (mut state, effects) = load(Cached {
        hand: Some(HeldHand::default()),
        flavor: Some(flavor("Llanowar Elves")),
        ..cold()
    });
    assert!(
        matches!(state.hand(), Hand::Dealt { .. }),
        "the held hand deals at once"
    );
    assert_eq!(state.dealt_places(), None, "every fetch is still out");
    let _ = state.update(Action::DecksLoaded {
        ticket: ticket_of(&effects, decks_ticket),
        decks: Vec::new(),
    });
    let _ = state.update(Action::SuggestedLoaded {
        ticket: ticket_of(&effects, suggested_ticket),
        card: None,
    });
    let _ = state.update(Action::MaybeboardLoaded {
        ticket: ticket_of(&effects, maybe_ticket),
        card: None,
    });
    let _ = state.update(Action::NewestSetLoaded {
        ticket: ticket_of(&effects, set_ticket),
        set: None,
    });
    assert_eq!(state.dealt_places(), None, "Home's own reply is still out");
    let _ = state.update(Action::HomeLoaded {
        ticket: ticket_of(&effects, home_ticket),
        home: home_reply(Vec::new()),
    });
    assert_eq!(state.dealt_places(), Some(state.hand().label_chars()));
}

#[test]
fn a_signed_out_hand_waits_only_on_the_sources_it_asks() {
    let (mut state, effects) = load(Cached {
        user: None,
        ..cold()
    });
    let _ = state.update(Action::FlavorLoaded {
        ticket: ticket_of(&effects, flavor_ticket),
        flavor: Box::new(flavor("Llanowar Elves")),
    });
    assert_eq!(state.dealt_places(), None, "the newest set is still out");
    let _ = state.update(Action::NewestSetLoaded {
        ticket: ticket_of(&effects, set_ticket),
        set: Some(Box::new(set_card())),
    });
    assert_eq!(state.dealt_places(), Some(state.hand().label_chars()));
}

#[test]
fn a_loading_hand_ghosts_as_the_hand_last_dealt_when_the_client_remembers_it() {
    let (state, _) = load(Cached {
        places: Some(vec![8, 3, 10]),
        ..cold()
    });
    let hand = state.hand();
    assert_eq!(hand, Hand::Remembered(vec![8, 3, 10]));
    assert_eq!(hand.places(), 3);
    assert_eq!(hand.label_chars(), vec![8, 3, 10]);
    let (state, _) = load(cold());
    assert_eq!(state.hand(), Hand::Loading, "nothing remembered");
}

#[test]
fn a_hands_places_read_back_from_their_stored_line_for_the_user_they_were_dealt_to() {
    let user = Some(Uuid::from_u128(7));
    for owner in [user, None] {
        for places in [vec![4, 10, 10, 9, 8, 3, 10], vec![8, 3, 10], Vec::new()] {
            assert_eq!(
                places_from_line(&places_line(owner, &places), owner),
                Some(places.clone()),
                "{owner:?}: {places:?}"
            );
        }
    }
    let line = places_line(user, &[8, 3, 10]);
    assert_eq!(places_from_line(&line, Some(Uuid::from_u128(8))), None);
    assert_eq!(places_from_line(&line, None), None, "signed out");
    assert_eq!(places_line(None, &[8, 3, 10]), "|8 3 10");
    assert_eq!(places_from_line("8 3 10", None), None, "no owner");
    assert_eq!(places_from_line("|8 x 0", None), None, "not a count");
    assert_eq!(places_from_line("|8 -3", None), None, "not a count");
    assert_eq!(
        places_from_line("|1 1 1 1 1 1 1 1", None),
        None,
        "more places than a hand deals"
    );
    assert_eq!(
        places_from_line("|8 3 0", None),
        None,
        "every card's label has words"
    );
    assert_eq!(
        places_from_line("|400", None),
        None,
        "no label is that long"
    );
}

#[test]
fn a_gathered_card_has_the_height_the_rows_leave_over_it() {
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(near(gather_head(7, 1.3), 0.3), "{}", gather_head(7, 1.3));
    assert!(near(gather_head(5, 1.3), 0.3), "{}", gather_head(5, 1.3));
    assert!(near(gather_head(4, 1.0), 0.0), "a single strip leaves none");
    assert!(near(gather_head(1, 1.0), 0.0));
    assert!(near(gather_head(3, 1.3), 0.0), "never less than none");
    assert!(near(gather_head(12, 1.3), 0.3), "hidden cards add no row");
}

#[test]
fn the_two_row_hand_stands_its_larger_half_in_the_top_row_and_the_rest_below() {
    let places = |count: usize| -> Vec<(usize, usize, usize)> {
        (0..count)
            .map(|index| two_row_place(index, count).unwrap())
            .map(|place| (place.row, place.column, place.row_len))
            .collect()
    };
    assert_eq!(places(3), vec![(0, 0, 3), (0, 1, 3), (0, 2, 3)]);
    assert_eq!(places(4), vec![(0, 0, 4), (0, 1, 4), (0, 2, 4), (0, 3, 4)]);
    assert_eq!(
        places(5),
        vec![(0, 0, 3), (0, 1, 3), (0, 2, 3), (1, 0, 2), (1, 1, 2)]
    );
    assert_eq!(
        places(6),
        vec![
            (0, 0, 3),
            (0, 1, 3),
            (0, 2, 3),
            (1, 0, 3),
            (1, 1, 3),
            (1, 2, 3),
        ]
    );
    assert_eq!(
        places(7),
        vec![
            (0, 0, 4),
            (0, 1, 4),
            (0, 2, 4),
            (0, 3, 4),
            (1, 0, 3),
            (1, 1, 3),
            (1, 2, 3),
        ]
    );
    assert_eq!(places(TWO_ROW_HAND).last(), Some(&(1, 3, 4)));
    assert_eq!(two_row_place(3, 3), None, "past the hand");
    for count in 0..=TWO_ROW_HAND + 2 {
        let shown = count.min(TWO_ROW_HAND);
        let top = two_row_top(count);
        let bottom = shown - top;
        assert!(top <= TWO_ROW_LEN && bottom <= top, "{count}: {top}");
        assert!(
            bottom == 0 || top - bottom <= 1,
            "{count}: {top} over {bottom}"
        );
        assert_eq!(bottom == 0, shown <= TWO_ROW_LEN, "{count}");
    }
    assert_eq!(
        two_row_place(TWO_ROW_HAND, TWO_ROW_HAND + 1),
        None,
        "past the two-row hand"
    );
}

#[test]
fn each_row_of_the_two_row_hand_is_its_own_shallow_fan() {
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    for count in 1..=TWO_ROW_HAND {
        for index in 0..count {
            let place = two_row_place(index, count).unwrap();
            let wide = fan_pose(place.column, place.row_len);
            assert!(
                near(place.pose.turn_deg, wide.turn_deg * TWO_ROW_TURN_SCALE)
                    && near(place.pose.drop_rem, wide.drop_rem * TWO_ROW_DROP_SCALE),
                "card {index} of {count}: {place:?}"
            );
        }
    }
    let top_right = two_row_place(3, 7).unwrap().pose;
    assert!(
        near(top_right.turn_deg, 8.4) && near(top_right.drop_rem, 0.432),
        "{top_right:?}"
    );
    let bottom_left = two_row_place(4, 7).unwrap().pose;
    assert!(
        near(bottom_left.turn_deg, -5.6) && near(bottom_left.drop_rem, 0.192),
        "a bottom row card turns in its own row: {bottom_left:?}"
    );
}

#[test]
fn every_card_in_a_two_row_hands_row_turns_one_step_past_the_card_before_it() {
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(near(two_row_turn_step(7), 5.6), "{}", two_row_turn_step(7));
    assert!(near(two_row_turn_step(1), 0.0), "{}", two_row_turn_step(1));
    for count in 2..=TWO_ROW_HAND {
        let step = two_row_turn_step(count);
        let places: Vec<RowPlace> = (0..count)
            .filter_map(|index| two_row_place(index, count))
            .collect();
        for pair in places.windows(2) {
            if let [before, card] = pair
                && before.row == card.row
            {
                assert!(
                    near(card.pose.turn_deg - before.pose.turn_deg, step),
                    "{count}: {before:?} then {card:?}"
                );
            }
        }
    }
}

#[test]
fn the_second_row_leaves_the_top_rows_upper_half_showing() {
    const { assert!(TWO_ROW_TUCK > 0.0 && TWO_ROW_TUCK < 0.5) };
}

#[test]
fn only_a_card_with_a_neighbor_to_its_right_in_its_row_is_covered() {
    let covered: Vec<bool> = (0..7)
        .map(|index| two_row_place(index, 7).unwrap().covered())
        .collect();
    assert_eq!(covered, vec![true, true, true, false, true, true, false]);
    let rights: Vec<usize> = (0..7)
        .map(|index| two_row_place(index, 7).unwrap().right())
        .collect();
    assert_eq!(rights, vec![3, 2, 1, 0, 2, 1, 0]);
    for (count, want) in [
        (6, vec![true, true, false, true, true, false]),
        (5, vec![true, true, false, true, false]),
        (4, vec![true, true, true, false]),
    ] {
        let covered: Vec<bool> = (0..count)
            .map(|index| two_row_place(index, count).unwrap().covered())
            .collect();
        assert_eq!(covered, want, "{count}");
    }
}

#[test]
fn the_two_rows_count_the_labels_their_covered_cards_show() {
    let full = [
        DECK_SHORT,
        COMMANDERS,
        MAYBEBOARD,
        MOST_USED_SHORT,
        FEATURED_SHORT,
        SET_SHORT,
        LAST_ADDED_SHORT,
    ]
    .map(|label| label.chars().count());
    assert_eq!(
        two_row_labels(&full),
        vec![
            RowLabels {
                strips: 3,
                chars: 24
            },
            RowLabels {
                strips: 2,
                chars: 11
            },
        ]
    );
    assert_eq!(
        two_row_labels(&[4, 10]),
        vec![RowLabels {
            strips: 1,
            chars: 4
        }]
    );
    assert_eq!(two_row_labels(&[]), Vec::new());
    assert_eq!(
        two_row_labels(&full[1..]),
        vec![
            RowLabels {
                strips: 2,
                chars: 20
            },
            RowLabels {
                strips: 2,
                chars: 11
            },
        ],
        "six split three and three"
    );
    assert_eq!(
        two_row_labels(&[10, 10, 9, 8, 10]),
        vec![
            RowLabels {
                strips: 2,
                chars: 20
            },
            RowLabels {
                strips: 1,
                chars: 8
            },
        ],
        "five split three and two"
    );
    assert_eq!(
        two_row_labels(&[1; 9]),
        vec![
            RowLabels {
                strips: 3,
                chars: 3
            };
            2
        ],
        "a place past the two-row hand counts for nothing"
    );
}

#[test]
fn a_gathered_top_row_card_moves_down_by_the_rows_under_it() {
    assert_eq!(gather_rows(0, 7), Some(1));
    assert_eq!(gather_rows(3, 7), Some(1), "the top row's last card");
    assert_eq!(gather_rows(4, 7), Some(0), "the lowest row's first card");
    assert_eq!(gather_rows(6, 7), Some(0));
    assert_eq!(gather_rows(7, 7), None, "past the hand");
    assert_eq!(gather_rows(7, 9), Some(0), "the last card two rows show");
    assert_eq!(gather_rows(8, 9), None, "a card two rows hide");
    assert_eq!(gather_rows(1, 2), Some(0), "a hand of one row");
    assert_eq!(gather_rows(2, 6), Some(1), "the top row of three");
    assert_eq!(gather_rows(3, 6), Some(0));
    assert_eq!(gather_rows(2, 5), Some(1));
    assert_eq!(gather_rows(3, 5), Some(0));
}

#[test]
fn a_hands_labels_are_its_cards_short_labels_and_its_ghosts_stand_for_a_full_hands() {
    let hand = Hand::Dealt {
        cards: vec![HandCard {
            area: Area::Suggested,
            name: "Atraxa".to_owned(),
            image: None,
            destination: Destination::Commanders,
            card: card("Atraxa"),
        }],
    };
    assert_eq!(hand.label_chars(), vec![COMMANDERS.chars().count()]);
    let ghosts = Hand::Loading.label_chars();
    assert_eq!(ghosts.len(), Hand::Loading.places());
    let full =
        [DECK_SHORT, COMMANDERS, MAYBEBOARD, MOST_USED_SHORT].map(|label| label.chars().count());
    assert_eq!(
        two_row_labels(&ghosts).first(),
        two_row_labels(&full).first(),
        "the ghost's top row is as wide as a full hand's"
    );
    let all = [
        DECK_SHORT,
        COMMANDERS,
        MAYBEBOARD,
        MOST_USED_SHORT,
        FEATURED_SHORT,
        SET_SHORT,
        LAST_ADDED_SHORT,
    ]
    .map(|label| label.chars().count());
    assert_eq!(ghosts, all.to_vec(), "the ghost stands for a full hand");
}

#[test]
fn the_countdown_reads_minutes_and_seconds_and_stops_at_zero() {
    let at = noon() + Duration::seconds(65);
    assert_eq!(countdown(at, noon()), "01:05");
    assert_eq!(countdown(noon(), at), "00:00");
}

#[test]
fn explore_shows_the_days_guide_and_the_newest_release() {
    let release = |version: &str, entries: &[&str]| HttpRelease {
        version: version.to_owned(),
        date: String::new(),
        released_on: None,
        entries: entries.iter().map(|e| (*e).to_owned()).collect(),
    };
    let changelog = HttpChangelog {
        upcoming: vec![release("1.37.0", &["Not yet"])],
        releases: vec![
            release("1.36.3", &["Cards fan out on Home", "More"]),
            release("1.36.2", &["Older"]),
        ],
    };
    let day = NaiveDate::from_ymd_opt(2026, 12, 10).unwrap();
    let shown = explore(&changelog, Some(day));
    assert_eq!(
        shown.whats_new,
        Some(WhatsNew {
            version: "1.36.3".to_owned(),
            entry: "Cards fan out on Home".to_owned(),
        })
    );
    assert!(shown.guide.is_some());
    assert_ne!(
        explore(&changelog, Some(day)).guide,
        explore(&changelog, day.succ_opt()).guide,
        "the guide turns over each day"
    );
    assert_eq!(
        explore(&changelog, None).guide,
        None,
        "a client without guides"
    );
    let empty = HttpChangelog {
        upcoming: Vec::new(),
        releases: Vec::new(),
    };
    assert_eq!(explore(&empty, None).whats_new, None);
}

#[test]
fn the_newest_set_is_the_first_paper_set_of_its_own() {
    let set = |code: &str, digital: bool, parent: Option<&str>| CatalogSet {
        code: code.to_owned(),
        name: code.to_owned(),
        set_type: "expansion".to_owned(),
        released_at: None,
        card_count: 10,
        icon_svg_uri: String::new(),
        parent_set_code: parent.map(str::to_owned),
        digital,
        previewing: false,
    };
    let catalog = [
        set("ydsk", true, None),
        set("pdsk", false, Some("dsk")),
        set("dsk", false, None),
    ];
    assert_eq!(newest_set(&catalog).map(|s| s.code.as_str()), Some("dsk"));
}

#[test]
fn check_flavor_fetches_once_the_hour_turns_and_never_twice_at_once() {
    let (mut state, effects) = load(Cached {
        flavor: Some(flavor("Llanowar Elves")),
        ..cold()
    });
    assert!(!effects.iter().any(|e| flavor_ticket(e).is_some()));
    let later = noon() + Duration::hours(1);
    let first = state.update(Action::CheckFlavor { now: later });
    assert!(matches!(first.as_slice(), [Effect::FetchFlavor(_)]));
    assert_eq!(state.update(Action::CheckFlavor { now: later }), Vec::new());
}

#[test]
fn a_verified_user_is_greeted_once_per_launch() {
    let (mut state, effects) = load(cold());
    let ticket = ticket_of(&effects, user_ticket);
    let effects = state.update(Action::UserLoaded {
        ticket,
        user: user(true),
        greeted: false,
    });
    assert_eq!(
        effects,
        [
            Effect::MarkGreeted,
            Effect::Toast(Toast::quick(ToastKind::Info, "Hello, scotty!").carried())
        ]
    );
    assert!(
        state
            .update(Action::UserLoaded {
                ticket,
                user: user(true),
                greeted: true,
            })
            .is_empty(),
        "already greeted"
    );
}

#[test]
fn an_unverified_user_is_nudged_every_visit() {
    let (mut state, effects) = load(cold());
    let ticket = ticket_of(&effects, user_ticket);
    for greeted in [false, true] {
        assert_eq!(
            state.update(Action::UserLoaded {
                ticket,
                user: user(false),
                greeted,
            }),
            [Effect::Toast(Toast::quick(
                ToastKind::Warning,
                home::VERIFY_EMAIL
            ))],
            "greeted {greeted}"
        );
    }
}

#[test]
fn a_failed_user_refresh_greets_from_the_session_but_never_nudges() {
    let (mut state, effects) = load(cold());
    let ticket = ticket_of(&effects, user_ticket);
    let effects = state.update(Action::UserFailed {
        ticket,
        cached: Some(user(true)),
        greeted: false,
    });
    assert_eq!(effects.first(), Some(&Effect::MarkGreeted));
    for cached in [Some(user(false)), None] {
        assert!(
            state
                .update(Action::UserFailed {
                    ticket,
                    cached,
                    greeted: false,
                })
                .is_empty(),
            "an unverified or missing session user"
        );
    }
}

#[test]
fn every_link_navigates() {
    let mut state = State::new();
    for to in [
        Destination::Deck(Uuid::from_u128(9)),
        Destination::CreateDeck,
        Destination::Commanders,
        Destination::CommanderMaybeboard,
        Destination::Playstyle,
        Destination::Activity,
        Destination::Set("dsk".to_owned()),
        Destination::Changelog,
        Destination::Guide("swiping"),
    ] {
        assert_eq!(state.update(Action::Go(to.clone())), [Effect::Navigate(to)]);
    }
}

#[test]
fn the_copy_reads_as_designed() {
    assert_eq!(
        [TITLE, RECENT_DECKS, NEW_DECK, EXPLORE, WHATS_NEW, ACTIVITY],
        [
            "Home",
            "Recent decks",
            "Create deck",
            "Explore",
            "What's new",
            "Activity"
        ]
    );
    assert_eq!(
        [PLAYSTYLE, COMMANDERS, MAYBEBOARD, FEATURED],
        ["Playstyle", "Commanders", "Maybeboard", "Featured card"]
    );
}

#[test]
fn a_resting_card_names_its_area_and_a_lifted_one_says_what_it_is() {
    let areas = [
        Area::LastDeck("Elves".to_owned()),
        Area::Suggested,
        Area::Maybeboard,
        Area::Featured(noon()),
        Area::NewestSet("Duskmourn".to_owned()),
        Area::MostUsed,
        Area::LastAdded,
    ];
    assert_eq!(
        areas
            .each_ref()
            .map(|area| (area.short_label(), area.label())),
        [
            ("Deck", "Last deck modified"),
            ("Commanders", "Suggested commander"),
            ("Maybeboard", "Last commander added to maybeboard"),
            ("Featured", "Featured card"),
            ("Set", "Latest set"),
            ("Most used", "Your most used card"),
            ("Last added", "Last card added"),
        ]
    );
}

#[test]
fn a_selected_cards_button_names_where_it_goes() {
    let areas = [
        Area::LastDeck("Elves".to_owned()),
        Area::Suggested,
        Area::Maybeboard,
        Area::Featured(noon()),
        Area::NewestSet("Duskmourn".to_owned()),
        Area::MostUsed,
        Area::LastAdded,
    ];
    assert_eq!(
        areas.each_ref().map(Area::go_label),
        [
            "Open deck",
            "See commanders",
            "Open maybeboard",
            "Card details",
            "View set",
            "See playstyle",
            "Open deck",
        ]
    );
}

#[test]
fn the_hand_ghosts_until_homes_own_reply_lands() {
    let (mut state, effects) = load(cold());
    let _ = state.update(Action::DecksLoaded {
        ticket: ticket_of(&effects, decks_ticket),
        decks: Vec::new(),
    });
    let _ = state.update(Action::SuggestedLoaded {
        ticket: ticket_of(&effects, suggested_ticket),
        card: None,
    });
    let _ = state.update(Action::MaybeboardLoaded {
        ticket: ticket_of(&effects, maybe_ticket),
        card: None,
    });
    let _ = state.update(Action::FlavorLoaded {
        ticket: ticket_of(&effects, flavor_ticket),
        flavor: Box::new(flavor("Llanowar Elves")),
    });
    let _ = state.update(Action::NewestSetLoaded {
        ticket: ticket_of(&effects, set_ticket),
        set: None,
    });
    assert_eq!(state.hand(), Hand::Loading, "the two cards are still out");
    let kept = state.update(Action::HomeLoaded {
        ticket: ticket_of(&effects, home_ticket),
        home: home_reply(Vec::new()),
    });
    assert!(matches!(kept.as_slice(), [Effect::KeepHand(_)]), "{kept:?}");
    assert_eq!(
        labels(&state.hand()),
        [MOST_USED, FEATURED, LAST_ADDED].map(str::to_owned)
    );
}

#[test]
fn a_reply_with_neither_card_leaves_both_out() {
    let (mut state, effects) = load(cold());
    let _ = deal(&mut state, &effects, Vec::new(), None);
    let _ = state.update(Action::HomeLoaded {
        ticket: ticket_of(&effects, home_ticket),
        home: Box::new(HttpHome {
            through: december(16),
            week: Vec::new(),
            most_used: None,
            last_added: None,
        }),
    });
    let labels = labels(&state.hand());
    assert!(
        !labels.iter().any(|l| l == MOST_USED || l == LAST_ADDED),
        "{labels:?}"
    );
}

#[test]
fn a_failed_home_fetch_deals_the_hand_without_its_two_cards() {
    let (mut state, effects) = load(cold());
    let failed = state.update(Action::HomeFailed {
        ticket: ticket_of(&effects, home_ticket),
    });
    assert!(failed.is_empty(), "the other cards are still out");
    assert_eq!(state.week(december(16)), WeekView::Failed);
    assert_eq!(state.most_used, Slot::Settled(None));
    assert_eq!(state.last_added, Slot::Settled(None));
}

#[test]
fn retrying_a_failed_week_fetches_it_again_and_draws_it() {
    let (mut state, effects) = load(cold());
    let _ = state.update(Action::HomeFailed {
        ticket: ticket_of(&effects, home_ticket),
    });
    assert_eq!(state.week(december(16)), WeekView::Failed);
    let retry = state.update(Action::RetryWeek);
    let [Effect::FetchHome(ticket)] = retry.as_slice() else {
        panic!("retry: {retry:?}");
    };
    assert_eq!(state.week(december(16)), WeekView::Loading);
    let _ = state.update(Action::HomeLoaded {
        ticket: *ticket,
        home: home_reply(vec![outcome_day(14, [1, 2, 3, 4])]),
    });
    assert!(matches!(state.week(december(16)), WeekView::Loaded(_)));
}

#[test]
fn a_failed_home_refetch_keeps_what_is_held() {
    let (mut state, effects) = load(cold());
    let _ = state.update(Action::HomeLoaded {
        ticket: ticket_of(&effects, home_ticket),
        home: home_reply(vec![outcome_day(14, [1, 2, 3, 4])]),
    });
    let kept = deal(&mut state, &effects, Vec::new(), None);
    let [Effect::KeepHand(held)] = kept.as_slice() else {
        panic!("the settled hand is kept: {kept:?}");
    };
    assert!(held.week.is_some(), "the week is kept with the hand");
    let before = state.week(december(16));

    let (mut state, effects) = load(Cached {
        hand: Some(*held.clone()),
        ..cold()
    });
    assert_eq!(
        state.week(december(16)),
        before,
        "drawn at once from the copy held"
    );
    let _ = state.update(Action::HomeFailed {
        ticket: ticket_of(&effects, home_ticket),
    });
    assert_eq!(state.week(december(16)), before);
    assert!(matches!(state.most_used, Slot::Settled(Some(_))));
    assert!(matches!(state.last_added, Slot::Settled(Some(_))));
}

#[test]
fn a_late_home_reply_is_ignored() {
    let (mut state, effects) = load(cold());
    let older = ticket_of(&effects, home_ticket);
    let _ = state.update(Action::Load(Box::new(cold())));
    assert_eq!(
        state.update(Action::HomeLoaded {
            ticket: older,
            home: home_reply(Vec::new()),
        }),
        Vec::new()
    );
    assert_eq!(
        state.update(Action::HomeFailed { ticket: older }),
        Vec::new()
    );
    assert_eq!(state.most_used, Slot::Waiting);
    assert_eq!(state.week(december(16)), WeekView::Loading);
}

#[test]
fn a_signed_out_home_asks_for_no_home_data() {
    let (state, effects) = load(Cached {
        now: noon(),
        ..Cached::default()
    });
    assert!(!effects.iter().any(|e| home_ticket(e).is_some()));
    assert_eq!(state.most_used, Slot::Settled(None));
    assert_eq!(state.last_added, Slot::Settled(None));
}

#[test]
fn a_signed_out_home_draws_no_week_chart() {
    let (mut state, _) = load(Cached {
        now: noon(),
        ..Cached::default()
    });
    assert_eq!(state.week(december(16)), WeekView::SignedOut);

    let _ = state.update(Action::Load(Box::new(cold())));
    assert_eq!(
        state.week(december(16)),
        WeekView::Loading,
        "signed in, the week is on its way"
    );
}

#[test]
fn a_week_held_from_an_earlier_calendar_week_is_not_this_week() {
    let (mut state, effects) = load(cold());
    let kept = deal(&mut state, &effects, Vec::new(), None);
    let [Effect::KeepHand(held)] = kept.as_slice() else {
        panic!("the settled hand is kept: {kept:?}");
    };
    assert!(
        matches!(state.week(december(21)), WeekView::Loaded(_)),
        "a week that arrived on this visit stays"
    );

    let (mut state, effects) = load(Cached {
        hand: Some(*held.clone()),
        ..cold()
    });
    assert!(
        matches!(state.week(december(20)), WeekView::Loaded(_)),
        "Sunday the 20th closes the week of Wednesday the 16th"
    );
    assert_eq!(
        state.week(december(21)),
        WeekView::Loading,
        "Monday the 21st starts a new week"
    );
    let _ = state.update(Action::HomeFailed {
        ticket: ticket_of(&effects, home_ticket),
    });
    assert_eq!(state.week(december(21)), WeekView::Failed);
    assert!(matches!(state.week(december(20)), WeekView::Loaded(_)));
}

#[test]
fn the_week_runs_monday_to_sunday_with_days_to_come_empty() {
    let (mut state, effects) = load(cold());
    assert_eq!(state.week(december(16)), WeekView::Loading);
    let _ = state.update(Action::HomeLoaded {
        ticket: ticket_of(&effects, home_ticket),
        home: home_reply(vec![
            outcome_day(7, [10, 0, 0, 0]),
            outcome_day(9, [0, 5, 0, 0]),
            outcome_day(10, [100, 100, 100, 100]),
            outcome_day(14, [4, 9, 2, 1]),
            outcome_day(16, [1, 1, 1, 0]),
        ]),
    });
    let WeekView::Loaded(week) = state.week(december(16)) else {
        panic!("the week landed");
    };
    assert_eq!(
        week.days.map(|d| d.day),
        [14, 15, 16, 17, 18, 19, 20].map(december),
        "Monday first"
    );
    let zero = HttpSwipeOutcomes::default();
    assert_eq!(
        week.days.map(|d| d.outcomes),
        [
            Some(outcome_day(14, [4, 9, 2, 1]).outcomes),
            Some(zero),
            Some(outcome_day(16, [1, 1, 1, 0]).outcomes),
            None,
            None,
            None,
            None,
        ],
        "a day with no row is zero, a day past today is none"
    );
    assert_eq!(week.this_week, 19);
    assert_eq!(
        week.last_week, 15,
        "last week's Monday to Wednesday, not its Thursday"
    );
}

#[test]
fn a_sunday_week_ends_today_and_a_monday_week_starts_today() {
    let week_on = |through: u32, days: Vec<HttpOutcomeDay>| {
        Week {
            through: december(through),
            days,
        }
        .totals()
    };
    let sunday = week_on(
        20,
        vec![outcome_day(13, [1, 0, 0, 0]), outcome_day(20, [0, 0, 2, 0])],
    );
    assert_eq!(sunday.days.map(|d| d.day).first(), Some(&december(14)));
    assert!(sunday.days.iter().all(|d| d.outcomes.is_some()));
    assert_eq!((sunday.this_week, sunday.last_week), (2, 1));

    let monday = week_on(
        14,
        vec![outcome_day(7, [3, 0, 0, 0]), outcome_day(8, [9, 9, 9, 9])],
    );
    assert_eq!(monday.days.map(|d| d.day).first(), Some(&december(14)));
    assert_eq!(
        monday.days.iter().filter(|d| d.outcomes.is_some()).count(),
        1
    );
    assert_eq!((monday.this_week, monday.last_week), (0, 3));
}

/// The week of Monday the 14th through Wednesday the 16th: Monday busy, Tuesday quiet, Wednesday light.
fn midweek() -> WeekTotals {
    Week {
        through: december(16),
        days: vec![
            outcome_day(7, [5, 0, 0, 0]),
            outcome_day(14, [4, 9, 2, 1]),
            outcome_day(16, [1, 1, 1, 0]),
        ],
    }
    .totals()
}

#[test]
fn the_bars_scale_to_the_busiest_day_and_stack_in_outcome_order() {
    let bars = midweek().bars();
    assert_eq!(
        bars.iter().map(|bar| bar.letter).collect::<Vec<_>>(),
        ["M", "T", "W", "T", "F", "S", "S"]
    );
    let monday = bars.first().unwrap();
    assert_eq!(
        monday.fill,
        DayFill::Swiped {
            height_pct: 100,
            segments: vec![
                Segment {
                    outcome: Outcome::Added,
                    count: 4
                },
                Segment {
                    outcome: Outcome::Maybe,
                    count: 2
                },
                Segment {
                    outcome: Outcome::Removed,
                    count: 1
                },
                Segment {
                    outcome: Outcome::Skipped,
                    count: 9
                },
            ],
        },
        "Monday is the busiest day"
    );
    assert_eq!(
        monday.detail.as_deref(),
        Some("Mon: 4 added, 2 maybe, 1 removed, 9 skipped")
    );
    let tuesday = bars.get(1).unwrap();
    assert_eq!(tuesday.fill, DayFill::Empty);
    assert_eq!(tuesday.detail.as_deref(), Some("Tue: no swipes"));
    let wednesday = bars.get(2).unwrap();
    assert_eq!(
        wednesday.fill,
        DayFill::Swiped {
            height_pct: 19,
            segments: vec![
                Segment {
                    outcome: Outcome::Added,
                    count: 1
                },
                Segment {
                    outcome: Outcome::Maybe,
                    count: 1
                },
                Segment {
                    outcome: Outcome::Skipped,
                    count: 1
                },
            ],
        },
        "3 of 16 rounds up to 19%, and an outcome with none is left out"
    );
    assert_eq!(
        wednesday.detail.as_deref(),
        Some("Wed: 1 added, 1 maybe, 1 skipped")
    );
    for bar in bars.iter().skip(3) {
        assert_eq!(
            (&bar.fill, &bar.detail),
            (&DayFill::ToCome, &None),
            "{bar:?}"
        );
    }
}

#[test]
fn today_is_the_last_day_that_has_come() {
    let today: Vec<bool> = midweek().bars().iter().map(|bar| bar.today).collect();
    assert_eq!(today, [false, false, true, false, false, false, false]);

    let sunday = Week {
        through: december(20),
        days: Vec::new(),
    }
    .totals()
    .bars();
    assert!(sunday.last().unwrap().today, "{sunday:?}");
    assert!(
        sunday.iter().all(|bar| bar.fill == DayFill::Empty),
        "a week with no swipes is all empty slots"
    );
}

#[test]
fn a_single_swipe_in_a_busy_week_still_draws() {
    let bars = Week {
        through: december(15),
        days: vec![
            outcome_day(14, [0, 1000, 0, 0]),
            outcome_day(15, [1, 0, 0, 0]),
        ],
    }
    .totals()
    .bars();
    let DayFill::Swiped { height_pct, .. } = bars.get(1).unwrap().fill else {
        panic!("Tuesday has a bar: {bars:?}");
    };
    assert_eq!(height_pct, 1);
}

#[test]
fn the_summary_weighs_the_week_against_the_same_days_last_week() {
    let with = |this_week: u64, last_week: u64| {
        WeekTotals {
            this_week,
            last_week,
            ..midweek()
        }
        .summary()
    };
    assert_eq!(
        with(312, 272),
        "312 swipes, 40 more than this time last week"
    );
    assert_eq!(with(10, 12), "10 swipes, 2 fewer than this time last week");
    assert_eq!(with(7, 7), "7 swipes, same as this time last week");
    assert_eq!(with(1, 0), "1 swipe", "nothing to weigh against");
    assert_eq!(with(101, 0), "101 swipes", "nothing to weigh against");
    assert_eq!(with(0, 30), NO_SWIPES, "no zeros while the week has none");
    assert_eq!(
        midweek().summary(),
        "19 swipes, 14 more than this time last week"
    );
}

fn play_style_ticket(e: &Effect) -> Option<Ticket> {
    if let Effect::FetchPlayStyle(ticket) = e {
        Some(*ticket)
    } else {
        None
    }
}

/// Answers a load's playstyle, decks and own counts, the replies the sections wait on, the counts last.
fn answer(
    state: &mut State,
    effects: &[Effect],
    play_style: HttpPlayStyleSummary,
    decks: Vec<DeckProfile>,
    mine: Figures,
) {
    let remembered_new = state.sections().none();
    let play = ticket_of(effects, play_style_ticket);
    let _ = state.update(Action::PlayStyleLoaded {
        ticket: play,
        summary: play_style,
    });
    let _ = state.update(Action::DecksLoaded {
        ticket: ticket_of(effects, decks_ticket),
        decks,
    });
    assert!(
        remembered_new || state.sections().activity != Presence::Nothing,
        "not new until the counts say so"
    );
    let _ = state.update(Action::MyCountsLoaded {
        ticket: ticket_of(effects, my_counts_ticket),
        figures: mine,
    });
}

const NOTHING: Sections = Sections {
    activity: Presence::Nothing,
    play_style: Presence::Nothing,
};

#[test]
fn a_new_accounts_home_leaves_the_counts_the_week_and_playstyle_out() {
    let (mut state, effects) = load(cold());
    assert!(state.sections().waiting(), "nothing is known yet");
    answer(
        &mut state,
        &effects,
        summary(0, [0; 5], 0),
        Vec::new(),
        Figures::ZERO,
    );
    assert_eq!(state.sections(), NOTHING);
    assert!(state.sections().none());
    assert_eq!(
        state.kept_sections(),
        Some(KeptSections::None),
        "the next Home opens on the hand at once"
    );
}

#[test]
fn a_quiet_week_keeps_the_counts_and_this_week() {
    let (mut state, effects) = load(cold());
    answer(
        &mut state,
        &effects,
        summary(0, [0; 5], 0),
        Vec::new(),
        figures(2),
    );
    let _ = state.update(Action::HomeLoaded {
        ticket: ticket_of(&effects, home_ticket),
        home: home_reply(Vec::new()),
    });
    assert_eq!(
        state.sections(),
        Sections {
            activity: Presence::Something,
            play_style: Presence::Nothing,
        }
    );
    assert_eq!(state.kept_sections(), Some(KeptSections::Activity));
}

#[test]
fn a_deck_shows_the_sections_before_the_counts_answer() {
    let (mut state, effects) = load(cold());
    let _ = state.update(Action::DecksLoaded {
        ticket: ticket_of(&effects, decks_ticket),
        decks: vec![deck("Elves", 5, None)],
    });
    assert_eq!(state.sections().activity, Presence::Something);
}

#[test]
fn a_failed_load_is_not_an_empty_one() {
    let (mut state, effects) = load(cold());
    let _ = state.update(Action::MyCountsFailed {
        ticket: ticket_of(&effects, my_counts_ticket),
    });
    let play = ticket_of(&effects, play_style_ticket);
    let _ = state.update(Action::PlayStyleFailed { ticket: play });
    assert_eq!(state.sections(), Sections::default());
    assert_eq!(state.kept_sections(), None, "a failure proves nothing");
    let _ = state.update(Action::RetryPlayStyle);
    assert_eq!(
        state.sections().play_style,
        Presence::Something,
        "the bar stays while its Retry is out"
    );
}

#[test]
fn zeros_from_an_earlier_visit_wait_for_this_one() {
    let earlier = || Cached {
        mine: Some(CachedFigures {
            figures: Figures::ZERO,
            age: Age::Fresh,
        }),
        play_style: Some(summary(0, [0; 5], 0)),
        decks: Some(Vec::new()),
        ..cold()
    };
    let (mut state, effects) = load(earlier());
    assert!(
        state.sections().waiting(),
        "a first deck or swipe since then would bring the sections back"
    );
    answer(
        &mut state,
        &effects,
        summary(1, [1, 0, 0, 0, 0], 0),
        vec![deck("Elves", 5, None)],
        figures(1),
    );
    assert_eq!(state.sections(), Sections::default());
    let (mut state, effects) = load(earlier());
    answer(
        &mut state,
        &effects,
        summary(0, [0; 5], 0),
        Vec::new(),
        Figures::ZERO,
    );
    assert_eq!(state.sections(), NOTHING);
}

#[test]
fn a_remembered_home_draws_its_sections_from_the_first_paint() {
    let (mut state, effects) = load(Cached {
        sections: Some(KeptSections::All),
        ..cold()
    });
    assert_eq!(state.sections(), Sections::default());
    answer(
        &mut state,
        &effects,
        summary(0, [0; 5], 0),
        Vec::new(),
        figures(3),
    );
    assert_eq!(
        state.sections(),
        Sections::default(),
        "nothing leaves mid-visit"
    );
    assert_eq!(state.kept_sections(), Some(KeptSections::Activity));
}

#[test]
fn a_remembered_home_without_colors_draws_the_rest_from_the_first_paint() {
    for active in [false, true] {
        let (mut state, effects) = load(Cached {
            sections: Some(KeptSections::Activity),
            active,
            ..cold()
        });
        let no_colors = Sections {
            activity: Presence::Something,
            play_style: Presence::Nothing,
        };
        assert_eq!(state.sections(), no_colors, "active {active}");
        assert!(!state.sections().waiting(), "active {active}");
        answer(
            &mut state,
            &effects,
            summary(1, [3, 0, 0, 0, 0], 3),
            Vec::new(),
            figures(3),
        );
        assert_eq!(
            state.sections(),
            Sections::default(),
            "the first colors show once they answer, active {active}"
        );
    }
}

#[test]
fn a_remembered_new_account_opens_on_the_hand_with_nothing_to_wait_for() {
    let remembered = || Cached {
        sections: Some(KeptSections::None),
        ..cold()
    };
    let (mut state, effects) = load(remembered());
    assert_eq!(state.sections(), NOTHING, "the hand has its place at once");
    assert_eq!(state.kept_sections(), None, "nothing has answered yet");
    answer(
        &mut state,
        &effects,
        summary(0, [0; 5], 0),
        Vec::new(),
        Figures::ZERO,
    );
    assert_eq!(state.sections(), NOTHING);

    let (mut state, effects) = load(remembered());
    answer(
        &mut state,
        &effects,
        summary(0, [0; 5], 0),
        Vec::new(),
        figures(3),
    );
    assert_eq!(
        state.sections().activity,
        Presence::Something,
        "activity from another device shows once it answers"
    );
    assert_eq!(state.kept_sections(), Some(KeptSections::Activity));

    let (state, _) = load(Cached {
        active: true,
        ..remembered()
    });
    assert_eq!(state.sections().activity, Presence::Something);
    assert!(
        state.sections().waiting(),
        "a swipe since then makes the memory old"
    );
}

#[test]
fn a_new_accounts_loading_hand_holds_the_places_its_dealt_hand_takes() {
    let (mut state, effects) = load(cold());
    assert_eq!(state.hand(), Hand::Loading, "not known to be new yet");
    answer(
        &mut state,
        &effects,
        summary(0, [0; 5], 0),
        Vec::new(),
        Figures::ZERO,
    );
    assert_eq!(state.sections(), NOTHING);
    let everyones = vec![FEATURED_SHORT.len(), SET_SHORT.len()];
    assert_eq!(state.hand(), Hand::Remembered(everyones.clone()));
    let _ = state.update(Action::MaybeboardLoaded {
        ticket: ticket_of(&effects, maybe_ticket),
        card: Some(Box::new(card("Krenko, Mob Boss"))),
    });
    let mut with_maybeboard = vec![MAYBEBOARD.len()];
    with_maybeboard.extend(everyones);
    assert_eq!(state.hand(), Hand::Remembered(with_maybeboard));

    let (state, _) = load(Cached {
        sections: Some(KeptSections::None),
        places: Some(vec![8]),
        ..cold()
    });
    assert_eq!(
        state.hand(),
        Hand::Remembered(vec![8]),
        "a hand remembered says more"
    );
}

#[test]
fn signed_out_and_everybodys_counts_keep_the_sections() {
    let (state, _) = load(Cached {
        user: None,
        ..cold()
    });
    assert_eq!(state.sections(), Sections::default());
    let (mut state, _) = load(Cached {
        scope: Scope::Everybody,
        ..cold()
    });
    assert_eq!(state.sections().activity, Presence::Something);
    let _ = state.update(Action::PickScope {
        scope: Scope::OnlyMe,
        mine_fresh: false,
        everybody_fresh: true,
    });
    assert_eq!(
        state.sections().activity,
        Presence::Something,
        "the pair just pressed stays"
    );
}

#[test]
fn kept_sections_read_back_for_their_user_only() {
    let user = Uuid::from_u128(7);
    for kept in [
        KeptSections::All,
        KeptSections::Activity,
        KeptSections::None,
    ] {
        let line = kept.line(user);
        assert_eq!(KeptSections::from_line(&line, user), Some(kept));
        assert_eq!(KeptSections::from_line(&line, Uuid::from_u128(8)), None);
    }
    for line in ["", "???", &format!("{user}|"), &format!("{user}|some")] {
        assert_eq!(KeptSections::from_line(line, user), None, "{line}");
    }
}

/// Recent decks loads as many rows as it last stood, three at most, and the next Home is told how many it stands now.
#[test]
fn recent_decks_loads_as_many_rows_as_it_last_stood() {
    let (state, _) = load(cold());
    assert_eq!(state.deck_ghosts(), LATEST_DECKS, "a first open");
    assert_eq!(state.kept_deck_rows(), None, "nothing to count yet");
    for held in 0..=5 {
        let rows = held.min(LATEST_DECKS);
        let (mut state, effects) = load(Cached {
            deck_rows: Some(rows),
            ..cold()
        });
        assert_eq!(state.deck_ghosts(), rows);
        let _ = state.update(Action::DecksLoaded {
            ticket: ticket_of(&effects, decks_ticket),
            decks: (0..held).map(|_| deck("Elves", 5, None)).collect(),
        });
        assert_eq!(state.kept_deck_rows(), Some(rows), "{held} decks");
    }
}

#[test]
fn kept_deck_rows_read_back_for_their_user_only() {
    let user = Uuid::from_u128(7);
    for rows in 0..=LATEST_DECKS {
        let line = deck_rows_line(user, rows);
        assert_eq!(deck_rows_from_line(&line, user), Some(rows));
        assert_eq!(deck_rows_from_line(&line, Uuid::from_u128(8)), None);
    }
    for line in [
        "",
        "???",
        &format!("{user}|"),
        &format!("{user}|4"),
        &format!("{user}|-1"),
    ] {
        assert_eq!(deck_rows_from_line(line, user), None, "{line}");
    }
}

#[test]
fn a_swipe_the_server_has_not_counted_yet_brings_the_counts_back() {
    let (mut state, effects) = load(Cached {
        active: true,
        ..cold()
    });
    assert_eq!(state.sections().activity, Presence::Something);
    answer(
        &mut state,
        &effects,
        summary(0, [0; 5], 0),
        Vec::new(),
        Figures::ZERO,
    );
    assert_eq!(state.sections().activity, Presence::Something);
    assert_eq!(
        state.kept_sections(),
        None,
        "not remembered until it is counted"
    );
}

#[test]
fn refused_counts_say_so_with_retry_and_a_retry_loads_them() {
    let (mut state, effects) = load(cold());
    assert_eq!(state.counts_failed(), None, "they are still loading");
    let _ = state.update(Action::MyCountsFailed {
        ticket: ticket_of(&effects, my_counts_ticket),
    });
    assert_eq!(state.counts_failed(), Some(MY_COUNTS_FAILED));
    let again = state.update(Action::RetryCounts);
    assert_eq!(state.counts_failed(), None, "the Retry is out");
    assert_eq!(state.figures(), Figures::default(), "a ghost, not zeros");
    let _ = state.update(Action::MyCountsLoaded {
        ticket: ticket_of(&again, my_counts_ticket),
        figures: figures(4),
    });
    assert_eq!(state.counts_failed(), None);
    assert_eq!(state.figures(), figures(4));
}

#[test]
fn counts_held_stay_when_a_refresh_is_refused() {
    let (mut state, effects) = load(Cached {
        mine: Some(held(4, Age::Stale)),
        ..cold()
    });
    let _ = state.update(Action::MyCountsFailed {
        ticket: ticket_of(&effects, my_counts_ticket),
    });
    assert_eq!(state.counts_failed(), None);
    assert_eq!(state.figures(), figures(4));
}

#[test]
fn everybodys_refused_counts_say_so_instead_of_loading_for_good() {
    let (mut state, effects) = load(Cached {
        scope: Scope::Everybody,
        ..cold()
    });
    let _ = state.update(Action::CountsFailed {
        ticket: ticket_of(&effects, counts_ticket),
    });
    assert_eq!(state.counts_failed(), Some(COUNTS_FAILED));
    let again = state.update(Action::RetryCounts);
    let _ = state.update(Action::CountsLoaded {
        ticket: ticket_of(&again, counts_ticket),
        figures: figures(9),
    });
    assert_eq!(state.counts_failed(), None);
    assert_eq!(state.figures(), figures(9));
}

#[test]
fn a_new_account_with_refused_counts_keeps_the_failure_on_the_page_through_a_retry() {
    let (mut state, effects) = load(Cached {
        sections: Some(KeptSections::None),
        ..cold()
    });
    let _ = state.update(Action::PlayStyleLoaded {
        ticket: ticket_of(&effects, play_style_ticket),
        summary: summary(0, [0; 5], 0),
    });
    let _ = state.update(Action::DecksLoaded {
        ticket: ticket_of(&effects, decks_ticket),
        decks: Vec::new(),
    });
    let _ = state.update(Action::MyCountsFailed {
        ticket: ticket_of(&effects, my_counts_ticket),
    });
    assert_eq!(state.sections().activity, Presence::Something);
    assert_eq!(state.counts_failed(), Some(MY_COUNTS_FAILED));
    assert_eq!(state.kept_sections(), None, "a failure proves nothing");
    let again = state.update(Action::RetryCounts);
    assert_eq!(state.sections().activity, Presence::Something);
    let _ = state.update(Action::MyCountsLoaded {
        ticket: ticket_of(&again, my_counts_ticket),
        figures: Figures::ZERO,
    });
    assert_eq!(
        state.sections(),
        NOTHING,
        "zeros from the server are a new account's"
    );
}

/// With no deck and nothing remembered, the hand holds two cards or up to four, which stand at
/// different heights, so the page waits for the two that vary.
#[test]
fn a_first_open_with_no_deck_waits_for_the_commander_cards_to_place_the_hand() {
    for active in [false, true] {
        let (mut state, effects) = load(Cached { active, ..cold() });
        assert!(!state.hand_unplaced(), "the sections hold the page so far");
        answer(
            &mut state,
            &effects,
            summary(0, [0; 5], 0),
            Vec::new(),
            Figures::ZERO,
        );
        assert!(state.hand_unplaced(), "active {active}");
        let _ = state.update(Action::MaybeboardLoaded {
            ticket: ticket_of(&effects, maybe_ticket),
            card: Some(Box::new(card("Krenko, Mob Boss"))),
        });
        assert!(state.hand_unplaced(), "the suggested card is still out");
        let _ = state.update(Action::SuggestedLoaded {
            ticket: ticket_of(&effects, suggested_ticket),
            card: None,
        });
        assert!(!state.hand_unplaced());
        assert_eq!(
            state.hand(),
            Hand::Remembered(vec![
                MAYBEBOARD.len(),
                FEATURED_SHORT.len(),
                SET_SHORT.len()
            ]),
            "active {active}"
        );
    }
}

#[test]
fn a_hand_never_holds_the_page_back_once_a_visit_is_remembered_or_there_is_a_deck() {
    let no_deck = || summary(0, [0; 5], 0);
    let remembered = vec![
        Cached {
            places: Some(vec![8, 3]),
            ..cold()
        },
        Cached {
            sections: Some(KeptSections::None),
            ..cold()
        },
        Cached {
            sections: Some(KeptSections::Activity),
            ..cold()
        },
        Cached {
            sections: Some(KeptSections::All),
            ..cold()
        },
    ];
    for cached in remembered {
        let (mut state, effects) = load(cached.clone());
        answer(&mut state, &effects, no_deck(), Vec::new(), Figures::ZERO);
        assert!(!state.hand_unplaced(), "{cached:?}");
    }
    let (mut state, effects) = load(cold());
    answer(
        &mut state,
        &effects,
        summary(1, [4; 5], 0),
        vec![deck("Elves", 5, None)],
        Figures::ZERO,
    );
    assert!(!state.hand_unplaced(), "a deck fills the hand");
}

#[test]
fn a_deck_list_read_elsewhere_stands_in_for_a_failed_load() {
    let (mut state, effects) = load(cold());
    let _ = state.update(Action::DecksFailed {
        ticket: ticket_of(&effects, decks_ticket),
    });
    assert_eq!(state.recent_decks(), RecentDecks::Failed);
    let _ = state.update(Action::DecksListed {
        decks: vec![deck("Elves", 5, None)],
    });
    assert!(
        matches!(state.recent_decks(), RecentDecks::Loaded(rows) if rows.len() == 1),
        "the list another place loaded"
    );

    let (mut state, effects) = load(cold());
    let _ = state.update(Action::DecksLoaded {
        ticket: ticket_of(&effects, decks_ticket),
        decks: vec![deck("Elves", 5, None)],
    });
    let _ = state.update(Action::DecksListed { decks: Vec::new() });
    assert!(
        matches!(state.recent_decks(), RecentDecks::Loaded(_)),
        "Home's own load stays"
    );
}
