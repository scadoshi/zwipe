#![expect(
    clippy::wildcard_enum_match_arm,
    reason = "a test picks out the effects it checks and passes over the rest"
)]

use chrono::{Days, TimeZone};
use zwipe_core::domain::user::{Email, Username};
use zwipe_core::http::contracts::metrics::HttpLifetimeCounters;
use zwipe_core::http::contracts::suggestions::{
    HttpColorAffinity, HttpColorCards, HttpColorMap, HttpCommanderSuggestion, HttpHomeHand,
    HttpHomeWeek, HttpLastAdded, HttpNewestSet, HttpPetCard, HttpPlayStyleSummary,
    HttpSuggestionReasons, HttpWeekDay, HttpWeekTotals,
};

use super::view::{self, card_image_from_art, countdown};
use super::*;
use crate::test_support::{card, deck_profile};
use crate::toast::ToastKind;

/// Wednesday 9 December 2026, mid-hour.
fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 9, 12, 34, 0).unwrap()
}

fn today() -> NaiveDate {
    now().date_naive()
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

fn counters(decks: i32, searches: i64, swipes: i64) -> HttpLifetimeCounters {
    HttpLifetimeCounters {
        user_id: Uuid::nil(),
        swipes_right: swipes,
        swipes_left: 0,
        swipes_up: 0,
        swipes_down: 0,
        searches,
        decks_created: decks,
        decks_completed: 0,
        updated_at: now(),
    }
}

/// A week through today with `days` from Monday, each (added, maybe, skipped), and `last` as
/// last week's total, all skips.
fn week_of(days: &[(u32, u32, u32)], last: u32) -> HttpHomeWeek {
    let monday = today().checked_sub_days(Days::new(2)).unwrap();
    HttpHomeWeek {
        through: today(),
        monday,
        days: std::array::from_fn(|i| {
            let (added, maybed, skipped) = days.get(i).copied().unwrap_or_default();
            HttpWeekDay {
                day: monday
                    .checked_add_days(Days::new(u64::try_from(i).unwrap()))
                    .unwrap(),
                added,
                maybed,
                skipped,
            }
        }),
        last_week: HttpWeekTotals {
            skipped: last,
            ..HttpWeekTotals::default()
        },
    }
}

/// Playstyle over `decks` decks with these cards per color, WUBRG, then colorless.
fn style(decks: u32, cards: [u32; 5], colorless: u32) -> HttpPlayStyleSummary {
    HttpPlayStyleSummary {
        deck_count: decks,
        color_map: Some(HttpColorMap {
            colors: ["W", "U", "B", "R", "G"]
                .iter()
                .zip(cards)
                .map(|(color, cards)| HttpColorCards {
                    color: (*color).to_owned(),
                    cards,
                })
                .collect(),
            colorless_cards: colorless,
            pairs: Vec::new(),
        }),
    }
}

/// A busy user's call: twelve decks, three days of swipes, every hand card.
fn full_home() -> HttpHome {
    HttpHome {
        counts: counters(12, 318, 2847),
        play_style: style(12, [112, 77, 70, 101, 104], 272),
        week: week_of(&[(31, 7, 24), (61, 9, 30), (0, 0, 0)], 150),
        hand: HttpHomeHand {
            pet: Some(HttpPetCard {
                card: card("Heroes' Podium"),
                decks: 4,
            }),
            last_added: Some(HttpLastAdded {
                card: card("Bojuka Bog"),
                deck_id: Uuid::nil(),
            }),
            maybeboard_newest: Some(card("Prosper, Tome-Bound")),
            newest_set: Some(HttpNewestSet {
                code: "dsc".to_owned(),
                name: "Darkhold Destiny Commander".to_owned(),
                card: card("Gargantos, the Endbringer"),
            }),
        },
    }
}

/// A brand-new user's call.
fn new_home() -> HttpHome {
    HttpHome {
        counts: counters(0, 0, 0),
        play_style: HttpPlayStyleSummary {
            deck_count: 0,
            color_map: None,
        },
        week: week_of(&[], 0),
        hand: HttpHomeHand {
            pet: None,
            last_added: None,
            maybeboard_newest: None,
            newest_set: full_home().hand.newest_set,
        },
    }
}

fn recent(name: &str) -> RecentDeck {
    let mut profile = deck_profile(name);
    profile.commander_name = Some("Ziatora, the Incinerator".to_owned());
    profile.commander_art_url =
        Some("https://cards.scryfall.io/art_crop/front/6/8/68cc.jpg?1".to_owned());
    profile.commander_id = Some(Uuid::new_v4());
    RecentDeck::from(&profile)
}

fn suggestions(colors: &[(&str, u32)], decks: u32) -> HttpCommanderSuggestions {
    HttpCommanderSuggestions {
        suggestions: vec![HttpCommanderSuggestion {
            card: card("Krenko, Mob Boss"),
            reasons: HttpSuggestionReasons {
                tags: Vec::new(),
                colors: colors
                    .iter()
                    .map(|(color, decks)| HttpColorAffinity {
                        color: (*color).to_owned(),
                        decks: *decks,
                    })
                    .collect(),
            },
        }],
        deck_count: decks,
        profile: None,
    }
}

/// A signed-in Home loaded with nothing held, its opening effects.
fn opened() -> (State, Vec<Effect>) {
    let mut state = State::new();
    let effects = state.update(Action::Load(Box::new(Cached {
        user: Some(Uuid::nil()),
        scope: Scope::OnlyMe,
        now: now(),
        ..Cached::default()
    })));
    (state, effects)
}

fn ticket_of(effects: &[Effect], pick: fn(&Effect) -> Option<Ticket>) -> Ticket {
    effects.iter().find_map(pick).unwrap()
}

/// Home with every part landed.
fn landed(
    home: HttpHome,
    decks: Vec<RecentDeck>,
    suggested: Option<HttpCommanderSuggestions>,
) -> State {
    let (mut state, effects) = opened();
    let t = ticket_of(&effects, |e| match e {
        Effect::FetchHome(t) => Some(*t),
        _ => None,
    });
    let _ = state.update(Action::HomeLoaded {
        ticket: t,
        home: Box::new(home),
    });
    let t = ticket_of(&effects, |e| match e {
        Effect::FetchDecks(t) => Some(*t),
        _ => None,
    });
    let _ = state.update(Action::DecksLoaded { ticket: t, decks });
    let t = ticket_of(&effects, |e| match e {
        Effect::FetchSuggestions(t) => Some(*t),
        _ => None,
    });
    let _ = state.update(match suggested {
        Some(s) => Action::SuggestionsLoaded {
            ticket: t,
            suggestions: Box::new(s),
        },
        None => Action::SuggestionsFailed { ticket: t },
    });
    let t = ticket_of(&effects, |e| match e {
        Effect::FetchFlavor(t) => Some(*t),
        _ => None,
    });
    let _ = state.update(Action::FlavorLoaded {
        ticket: t,
        flavor: Box::new(FlavorCard::fetched(card("Loot, the Anomaly"), now())),
    });
    state
}

#[test]
fn opening_signed_in_asks_for_every_part_then_offers_the_hint() {
    let (_, effects) = opened();
    let kinds: Vec<&str> = effects
        .iter()
        .map(|e| match e {
            Effect::FetchUser(_) => "user",
            Effect::FetchSettings => "settings",
            Effect::FetchCounts(_) => "counts",
            Effect::FetchHome(_) => "home",
            Effect::FetchDecks(_) => "decks",
            Effect::FetchSuggestions(_) => "suggestions",
            Effect::FetchFlavor(_) => "flavor",
            Effect::OfferHint(_) => "hint",
            _ => "other",
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "user",
            "settings",
            "counts",
            "home",
            "decks",
            "suggestions",
            "flavor",
            "hint"
        ]
    );
}

#[test]
fn opening_signed_out_asks_for_nothing_personal() {
    let mut state = State::new();
    let effects = state.update(Action::Load(Box::new(Cached {
        now: now(),
        ..Cached::default()
    })));
    assert!(effects.iter().all(|e| !matches!(
        e,
        Effect::FetchHome(_) | Effect::FetchDecks(_) | Effect::FetchSuggestions(_)
    )));
}

#[test]
fn everything_ghosts_until_its_part_lands() {
    let (state, _) = opened();
    assert_eq!(state.activity(), ActivityLine::Loading);
    assert_eq!(state.week(), Week::Loading);
    assert_eq!(state.play_style(), PlayStyle::Loading);
    assert_eq!(state.hand(), Hand::Loading);
    assert_eq!(state.decks(), Decks::Loading);
    assert_eq!(state.explore(today()), None);
}

#[test]
fn a_reply_to_an_older_fetch_changes_nothing() {
    let (mut state, first) = opened();
    let old = ticket_of(&first, |e| match e {
        Effect::FetchHome(t) => Some(*t),
        _ => None,
    });
    let _ = state.update(Action::HomeFailed { ticket: old });
    let retry = state.update(Action::RetryHome);
    assert!(matches!(retry.as_slice(), [Effect::FetchHome(_)]));
    let _ = state.update(Action::HomeLoaded {
        ticket: old,
        home: Box::new(full_home()),
    });
    assert_eq!(state.week(), Week::Loading);
}

#[test]
fn a_failed_call_with_nothing_held_offers_retry() {
    let (mut state, effects) = opened();
    let t = ticket_of(&effects, |e| match e {
        Effect::FetchHome(t) => Some(*t),
        _ => None,
    });
    assert!(!state.home_failed());
    let _ = state.update(Action::HomeFailed { ticket: t });
    assert!(state.home_failed());
}

#[test]
fn you_reads_the_users_counts_with_singulars_and_grouping() {
    let state = landed(full_home(), vec![recent("A")], None);
    let ActivityLine::Stats(figures) = state.activity() else {
        panic!("{:?}", state.activity());
    };
    let words: Vec<String> = figures
        .iter()
        .map(|s| format!("{} {}", s.value, s.words))
        .collect();
    assert_eq!(words, ["12 decks created", "318 searches", "2,847 swipes"]);
    let mut low = full_home();
    low.counts = counters(1, 1, 1);
    let ActivityLine::Stats(figures) = landed(low, vec![recent("A")], None).activity() else {
        panic!("not figures");
    };
    let words: Vec<&str> = figures.iter().map(|s| s.words).collect();
    assert_eq!(words, ["deck created", "search", "swipe"]);
}

#[test]
fn a_new_user_sees_everybodys_counts_until_they_pick_you_which_shows_one_line() {
    let mut state = landed(new_home(), Vec::new(), None);
    assert_eq!(state.scope(), Scope::Everybody);
    let effects = state.update(Action::PickScope {
        scope: Scope::OnlyMe,
        everybody_fresh: true,
    });
    assert_eq!(effects, vec![Effect::SaveScope(Scope::OnlyMe)]);
    assert_eq!(state.scope(), Scope::OnlyMe);
    assert_eq!(state.activity(), ActivityLine::Nothing);
}

#[test]
fn picking_all_fetches_everybodys_counts_unless_fresh() {
    let mut state = landed(full_home(), vec![recent("A")], None);
    let effects = state.update(Action::PickScope {
        scope: Scope::Everybody,
        everybody_fresh: false,
    });
    assert!(matches!(
        effects.as_slice(),
        [Effect::SaveScope(Scope::Everybody), Effect::FetchCounts(_)]
    ));
}

#[test]
fn the_week_stacks_each_day_and_compares_with_the_same_days_last_week() {
    let state = landed(full_home(), vec![recent("A")], None);
    let Week::Bars {
        total,
        line,
        days,
        key,
    } = state.week()
    else {
        panic!("{:?}", state.week());
    };
    assert_eq!(total, 162);
    assert_eq!(line, "swipes so far, 12 more than this time last week");
    let letters: String = days.iter().map(|d| d.letter).collect();
    assert_eq!(letters, "MTWTFSS");
    assert!(days[2].today && days[3].future && !days[1].future);
    assert_eq!(days[1].height, 100.0);
    assert_eq!(days[2].total, Some(0));
    assert_eq!(days[3].total, None);
    assert_eq!(
        days[0].parts,
        vec![
            (Outcome::Added, 31),
            (Outcome::Maybe, 7),
            (Outcome::Skipped, 24)
        ]
    );
    assert_eq!(
        key,
        vec![
            (Outcome::Added, 92),
            (Outcome::Maybe, 16),
            (Outcome::Skipped, 54)
        ]
    );
}

#[test]
fn a_quiet_week_is_empty_slots_and_a_first_week_says_so() {
    let state = landed(new_home(), Vec::new(), None);
    let Week::Empty(days) = state.week() else {
        panic!("{:?}", state.week());
    };
    assert!(days.iter().all(|d| d.slot && d.total.is_none()));
    let mut low = new_home();
    low.play_style = style(1, [0, 0, 31, 0, 33], 36);
    low.week = week_of(&[(0, 0, 0), (4, 1, 3), (5, 1, 6)], 0);
    let Week::Bars { line, days, .. } = view::week(&low.week, Level::Low) else {
        panic!("not bars");
    };
    assert_eq!(line, "swipes so far, your first week");
    assert!(days[0].slot && days[0].total.is_none());
    assert_eq!(days[1].total, Some(8));
}

#[test]
fn playstyle_names_the_top_two_colors_and_shares_every_card() {
    let state = landed(full_home(), vec![recent("A")], None);
    let PlayStyle::Bar { line, segments } = state.play_style() else {
        panic!("{:?}", state.play_style());
    };
    assert_eq!(line, "Mostly white and green");
    let shares: Vec<u32> = segments.iter().map(|s| s.pct).collect();
    assert_eq!(shares, [15, 10, 10, 14, 14, 37]);
    assert_eq!(segments[3].chip(), "Red 14%");
    assert_eq!(segments[5].symbol(), "c");
    let one = view::play_style(&style(1, [0, 0, 31, 0, 33], 36));
    assert!(
        matches!(one, PlayStyle::Bar { line, .. } if line == "Green and black, from your one deck")
    );
    assert_eq!(
        landed(new_home(), Vec::new(), None).play_style(),
        PlayStyle::Empty
    );
}

#[test]
fn the_hand_deals_every_card_in_order_and_a_phone_keeps_five() {
    let state = landed(
        full_home(),
        vec![recent("Ziatora")],
        Some(suggestions(&[("R", 4)], 12)),
    );
    let Hand::Cards(cards) = state.hand() else {
        panic!("{:?}", state.hand());
    };
    let slots: Vec<Slot> = cards.iter().map(|c| c.slot).collect();
    assert_eq!(
        slots,
        [
            Slot::LastDeck,
            Slot::SuggestedCommander,
            Slot::CommanderMaybeboard,
            Slot::PetCard,
            Slot::Featured,
            Slot::NewestSet,
            Slot::LastCardAdded,
        ]
    );
    let phone: Vec<Slot> = cards.iter().filter(|c| c.phone).map(|c| c.slot).collect();
    assert_eq!(phone.len(), view::PHONE_HAND);
    assert!(!phone.contains(&Slot::NewestSet) && !phone.contains(&Slot::LastCardAdded));
    assert_eq!(
        cards[0].image.as_deref(),
        Some("https://cards.scryfall.io/normal/front/6/8/68cc.jpg?1")
    );
    assert!(cards[4].expires_at.is_some());
}

#[test]
fn a_new_users_hand_ends_on_the_first_deck_card_back() {
    let state = landed(new_home(), Vec::new(), None);
    let Hand::Cards(cards) = state.hand() else {
        panic!("{:?}", state.hand());
    };
    let slots: Vec<Slot> = cards.iter().map(|c| c.slot).collect();
    assert_eq!(slots, [Slot::Featured, Slot::NewestSet, Slot::FirstDeck]);
    let back = cards.last().unwrap();
    assert_eq!(back.destination, Destination::CreateDeck);
    assert!(back.image.is_none());
}

#[test]
fn the_hand_waits_for_the_featured_card() {
    let (mut state, effects) = opened();
    for effect in &effects {
        match effect {
            Effect::FetchHome(t) => {
                let _ = state.update(Action::HomeLoaded {
                    ticket: *t,
                    home: Box::new(full_home()),
                });
            }
            Effect::FetchDecks(t) => {
                let _ = state.update(Action::DecksLoaded {
                    ticket: *t,
                    decks: Vec::new(),
                });
            }
            Effect::FetchSuggestions(t) => {
                let _ = state.update(Action::SuggestionsFailed { ticket: *t });
            }
            _ => {}
        }
    }
    assert_eq!(state.hand(), Hand::Loading);
}

#[test]
fn recent_decks_lists_the_four_newest_or_the_one_first_deck_entry() {
    let decks: Vec<RecentDeck> = (0..6).map(|i| recent(&format!("Deck {i}"))).collect();
    let state = landed(full_home(), decks, None);
    assert!(matches!(state.decks(), Decks::Rows(rows) if rows.len() == view::RECENT));
    assert_eq!(landed(new_home(), Vec::new(), None).decks(), Decks::Empty);
}

#[test]
fn explore_says_why_the_commander_is_suggested_by_level() {
    let full = landed(
        full_home(),
        vec![recent("Ziatora")],
        Some(suggestions(&[("R", 4)], 12)),
    );
    let entries = full.explore(today()).unwrap();
    assert_eq!(
        entries[0].hint,
        "Suggested commander: fits your red decks, 4 of 12"
    );
    assert_eq!(entries[1].line, "Darkhold Destiny Commander");
    assert_eq!(entries[1].destination, Destination::Set("dsc".to_owned()));
    assert!(entries[2].hint.starts_with("Guide: "));
    assert!(entries[3].line.starts_with("What's new: v"));
    let mut one = full_home();
    one.play_style = style(1, [0, 0, 31, 0, 33], 36);
    let low = landed(
        one,
        vec![recent("Gitrog lands")],
        Some(suggestions(&[("G", 1), ("B", 1)], 1)),
    );
    assert_eq!(
        low.explore(today()).unwrap()[0].hint,
        "Suggested commander: black and green, like your Gitrog lands deck"
    );
    let new = landed(new_home(), Vec::new(), Some(suggestions(&[], 0)));
    assert_eq!(new.explore(today()).unwrap()[0].hint, "Popular on Zwipe");
}

#[test]
fn the_guide_changes_with_the_day() {
    let a = view::guide_of_the_day(today()).unwrap();
    let b = view::guide_of_the_day(today().succ_opt().unwrap()).unwrap();
    assert_ne!(a.slug, b.slug);
}

#[test]
fn the_featured_countdown_reads_minutes_and_seconds_and_stops_at_zero() {
    let expires = now() + chrono::Duration::seconds(42 * 60 + 17);
    assert_eq!(countdown(expires, now()), "42:17");
    assert_eq!(countdown(now(), expires), "00:00");
}

#[test]
fn an_art_crop_points_at_its_full_card() {
    assert_eq!(
        card_image_from_art("https://x/art_crop/front/a.jpg").as_deref(),
        Some("https://x/normal/front/a.jpg")
    );
    assert_eq!(card_image_from_art("https://x/png/a.png"), None);
}

#[test]
fn opening_a_place_navigates_to_it() {
    let (mut state, _) = opened();
    assert_eq!(
        state.update(Action::Open(Destination::Playstyle)),
        vec![Effect::Navigate(Destination::Playstyle)]
    );
}

#[test]
fn the_user_is_greeted_once_per_launch_and_nudged_while_unverified() {
    let (mut state, effects) = opened();
    let t = ticket_of(&effects, |e| match e {
        Effect::FetchUser(t) => Some(*t),
        _ => None,
    });
    let effects = state.update(Action::UserLoaded {
        ticket: t,
        user: user(false),
        greeted: true,
    });
    assert!(matches!(
        effects.as_slice(),
        [Effect::Toast(toast)] if toast.kind == ToastKind::Warning
    ));
}

#[test]
fn the_featured_card_is_fetched_again_once_it_expires() {
    let mut state = landed(full_home(), Vec::new(), None);
    assert_eq!(state.update(Action::CheckFlavor { now: now() }), Vec::new());
    let later = now() + chrono::Duration::hours(2);
    assert!(matches!(
        state.update(Action::CheckFlavor { now: later }).as_slice(),
        [Effect::FetchFlavor(_)]
    ));
}
