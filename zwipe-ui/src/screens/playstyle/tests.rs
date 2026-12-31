use uuid::Uuid;
use zwipe_core::domain::card::scryfall_data::colors::Color::{Blue, Green, Red, White};
use zwipe_core::http::contracts::suggestions::{
    HttpColorAffinity, HttpColorCards, HttpColorIdentityCount, HttpColorMap, HttpProfileRole,
    HttpProfileTag, HttpSharedTag,
};

use super::*;
use crate::playstyle::{StapleDeck, named_staple_decks};
use crate::test_support::card;

/// A suggestion named `name` with `identity` and no reasons.
fn suggestion(name: &str, identity: &[Color]) -> HttpCommanderSuggestion {
    let mut card = card(name);
    card.scryfall_data.color_identity = identity.iter().copied().collect();
    HttpCommanderSuggestion {
        card,
        reasons: HttpSuggestionReasons {
            tags: Vec::new(),
            colors: Vec::new(),
        },
    }
}

/// A staple named `name` with `type_line` and `identity`, in `decks` decks.
fn staple(name: &str, type_line: &str, identity: &[Color], decks: u32) -> HttpStaple {
    let mut card = card(name);
    card.scryfall_data.type_line = Some(type_line.to_owned());
    card.scryfall_data.color_identity = identity.iter().copied().collect();
    HttpStaple {
        card,
        decks,
        deck_ids: vec![],
    }
}

fn names(suggestions: &[HttpCommanderSuggestion]) -> Vec<String> {
    suggestions
        .iter()
        .map(|s| s.card.scryfall_data.name.clone())
        .collect()
}

fn staple_names(staples: &[HttpStaple]) -> Vec<String> {
    staples
        .iter()
        .map(|s| s.card.scryfall_data.name.clone())
        .collect()
}

/// A profile over `deck_count` decks with no colors, roles, tags, staples or map.
fn bare_profile(deck_count: u32) -> HttpBuilderProfile {
    HttpBuilderProfile {
        deck_count,
        colors: Vec::new(),
        top_identity: None,
        tags: Vec::new(),
        roles: Vec::new(),
        staples: Vec::new(),
        color_map: None,
    }
}

/// A full profile over 4 decks: blue in 3, Azorius in 2, one ramp role with one tag, a color map with blue cards, and three staples.
fn full_profile() -> HttpBuilderProfile {
    HttpBuilderProfile {
        deck_count: 4,
        colors: vec![HttpColorAffinity {
            color: "U".to_owned(),
            decks: 3,
        }],
        top_identity: Some(HttpColorIdentityCount {
            colors: vec!["U".to_owned(), "W".to_owned()],
            decks: 2,
        }),
        tags: vec![HttpProfileTag {
            slug: "mana-rock".to_owned(),
            role: Some("ramp".to_owned()),
            decks: 3,
            cards: 7,
            score: 1.5,
        }],
        roles: vec![HttpProfileRole {
            role: "ramp".to_owned(),
            decks: 3,
            cards: 9,
            score: 1.5,
        }],
        staples: vec![
            staple("Sol Ring", "Artifact", &[], 4),
            staple("Counterspell", "Instant", &[Blue], 3),
            staple("Llanowar Elves", "Creature — Elf Druid", &[Green], 2),
        ],
        color_map: Some(HttpColorMap {
            colors: vec![HttpColorCards {
                color: "U".to_owned(),
                cards: 12,
            }],
            colorless_cards: 0,
            pairs: Vec::new(),
        }),
    }
}

fn found(
    suggestions: Vec<HttpCommanderSuggestion>,
    profile: Option<HttpBuilderProfile>,
) -> Box<HttpCommanderSuggestions> {
    let deck_count = profile.as_ref().map_or(0, |p| p.deck_count);
    Box::new(HttpCommanderSuggestions {
        suggestions,
        deck_count,
        profile,
    })
}

/// A state whose first load is out, with the ticket it holds.
fn loading() -> (State, Ticket) {
    let mut state = State::new();
    let effects = state.update(Action::Load);
    let [
        Effect::OfferHint(OneTimeHint::SuggestedCommanders),
        Effect::FetchSuggestions(ticket),
        Effect::FetchDeckProfiles,
    ] = effects.as_slice()
    else {
        panic!("Load offers the hint and fetches: {effects:?}");
    };
    (state, *ticket)
}

/// A state with `suggestions` and `profile` loaded.
fn loaded(suggestions: Vec<HttpCommanderSuggestion>, profile: HttpBuilderProfile) -> State {
    let (mut state, ticket) = loading();
    let found = found(suggestions, Some(profile));
    assert_eq!(state.update(Action::Loaded { ticket, found }), []);
    state
}

/// Krenko (R), Narset (WUR), Zada (R) and Kozilek (colorless), best fit first.
fn ranking() -> Vec<HttpCommanderSuggestion> {
    vec![
        suggestion("Krenko", &[Red]),
        suggestion("Narset", &[White, Blue, Red]),
        suggestion("Zada", &[Red]),
        suggestion("Kozilek", &[]),
    ]
}

/// `n` mono-red suggestions named r0, r1, ...
fn reds(n: usize) -> Vec<HttpCommanderSuggestion> {
    (0..n)
        .map(|i| suggestion(&format!("r{i}"), &[Red]))
        .collect()
}

fn fetch_ticket(effect: &Effect) -> Ticket {
    let Effect::FetchSuggestions(ticket) = effect else {
        panic!("a fetch: {effect:?}");
    };
    *ticket
}

#[test]
fn a_new_screen_is_loading_with_every_chip_on_all() {
    let state = State::new();
    assert_eq!(state.status(), Status::Loading);
    assert_eq!(state.message(), None);
    assert!(!state.shows_swipe(), "no Swipe until a deck is counted");
    assert_eq!(state.sections(), []);
    assert_eq!(state.identity(), None);
    assert_eq!(state.staple_type(), None);
    assert_eq!(state.staple_color(), None);
    assert!(!state.shows_staples());
}

#[test]
fn load_offers_the_hint_once_and_fetches_every_time() {
    let (mut state, _) = loading();
    let effects = state.update(Action::Load);
    assert!(
        matches!(
            effects.as_slice(),
            [Effect::FetchSuggestions(_), Effect::FetchDeckProfiles]
        ),
        "a second Load does not offer the hint again: {effects:?}"
    );
}

#[test]
fn a_landed_load_shows_the_ranking_and_the_profile() {
    let state = loaded(ranking(), full_profile());
    assert_eq!(state.status(), Status::Loaded);
    assert_eq!(state.message(), None);
    assert!(state.shows_swipe());
    assert_eq!(state.deck_count(), 4);
    assert_eq!(
        names(&state.rows()),
        ["Krenko", "Narset", "Zada", "Kozilek"]
    );
    assert_eq!(state.list_message(), None);
    assert_eq!(state.entries().len(), 4);
    assert!(state.profile().is_some());
}

#[test]
fn a_load_with_no_deck_is_the_cold_start() {
    let (mut state, ticket) = loading();
    let _ = state.update(Action::Loaded {
        ticket,
        found: found(Vec::new(), None),
    });
    assert_eq!(state.status(), Status::ColdStart);
    assert_eq!(state.message(), Some(COLD_START));
    assert!(!state.shows_swipe());
    assert_eq!(state.sections(), []);
    assert!(!state.shows_staples());
}

#[test]
fn a_failed_first_load_says_so() {
    let (mut state, ticket) = loading();
    assert_eq!(state.update(Action::Failed { ticket }), []);
    assert_eq!(state.status(), Status::Failed);
    assert_eq!(state.message(), Some(LOAD_FAILED));
}

#[test]
fn a_retry_after_a_failed_load_shows_it_loading() {
    let (mut state, ticket) = loading();
    let _ = state.update(Action::Failed { ticket });
    let effects = state.update(Action::Load);
    assert_eq!(state.status(), Status::Loading);
    assert_eq!(state.message(), None);
    let ticket = fetch_ticket(&effects[0]);
    let _ = state.update(Action::Failed { ticket });
    assert_eq!(state.status(), Status::Failed);
}

#[test]
fn a_failed_refetch_keeps_the_held_ranking() {
    let mut state = loaded(ranking(), full_profile());
    let effects = state.update(Action::SwipeClosed);
    let ticket = fetch_ticket(&effects[0]);
    let _ = state.update(Action::Failed { ticket });
    assert_eq!(state.status(), Status::Loaded, "the rows stay up");
    assert_eq!(state.entries().len(), 4);
}

#[test]
fn a_landed_load_clears_a_failure() {
    let (mut state, ticket) = loading();
    let _ = state.update(Action::Failed { ticket });
    let effects = state.update(Action::SwipeClosed);
    let ticket = fetch_ticket(&effects[0]);
    let _ = state.update(Action::Loaded {
        ticket,
        found: found(ranking(), Some(full_profile())),
    });
    assert_eq!(state.status(), Status::Loaded);
}

#[test]
fn a_late_load_reply_is_ignored() {
    let (mut state, first) = loading();
    let effects = state.update(Action::SwipeClosed);
    let second = fetch_ticket(&effects[0]);
    let _ = state.update(Action::Loaded {
        ticket: first,
        found: found(reds(3), Some(full_profile())),
    });
    assert_eq!(state.status(), Status::Loading, "the older reply landed");
    let _ = state.update(Action::Failed { ticket: first });
    assert_eq!(state.status(), Status::Loading, "the older failure landed");
    let _ = state.update(Action::Loaded {
        ticket: second,
        found: found(ranking(), Some(full_profile())),
    });
    assert_eq!(
        names(&state.rows()).first().map(String::as_str),
        Some("Krenko")
    );
    let _ = state.update(Action::Loaded {
        ticket: second,
        found: found(reds(3), Some(full_profile())),
    });
    assert_eq!(
        names(&state.rows()).first().map(String::as_str),
        Some("Krenko"),
        "a reply lands once"
    );
}

#[test]
fn an_empty_ranking_says_no_suggestions() {
    let state = loaded(Vec::new(), full_profile());
    assert_eq!(state.status(), Status::Loaded);
    assert_eq!(state.list_message().as_deref(), Some(NO_SUGGESTIONS));
}

#[test]
fn the_list_shows_the_first_ten_and_swipe_deals_them_all() {
    let state = loaded(reds(25), full_profile());
    assert_eq!(state.rows().len(), LIST_SIZE);
    assert_eq!(state.filtered().len(), 25);
}

#[test]
fn show_narrows_to_one_identity_and_all_undoes_it() {
    let mut state = loaded(ranking(), full_profile());
    assert_eq!(
        state.identities(),
        vec![vec![Red], vec![White, Blue, Red], vec![]]
    );
    let _ = state.update(Action::ToggleIdentity(vec![Red]));
    assert_eq!(state.identity(), Some([Red].as_slice()));
    assert_eq!(names(&state.rows()), ["Krenko", "Zada"]);
    let _ = state.update(Action::ToggleIdentity(vec![Red]));
    assert_eq!(state.identity(), None, "the picked chip again is All");
    let _ = state.update(Action::ToggleIdentity(vec![]));
    assert_eq!(names(&state.rows()), ["Kozilek"]);
    let _ = state.update(Action::ShowAll);
    assert_eq!(state.rows().len(), 4);
}

#[test]
fn swipe_closed_refetches_silently() {
    let mut state = loaded(ranking(), full_profile());
    let effects = state.update(Action::SwipeClosed);
    assert!(matches!(effects.as_slice(), [Effect::FetchSuggestions(_)]));
    assert_eq!(state.status(), Status::Loaded);
}

#[test]
fn a_staple_names_its_decks_from_the_deck_list() {
    let mut state = loaded(ranking(), full_profile());
    let krenko = Uuid::new_v4();
    let edgar = Uuid::new_v4();
    let mut sol_ring = staple("Sol Ring", "Artifact", &[], 3);
    sol_ring.deck_ids = vec![edgar, Uuid::new_v4(), krenko];
    assert!(
        named_staple_decks(&sol_ring.deck_ids, state.decks()).is_empty(),
        "no deck list yet, so no names"
    );
    let named = |id, name: &str| StapleDeck {
        id,
        name: name.to_owned(),
    };
    let _ = state.update(Action::DeckProfilesLoaded {
        decks: vec![named(krenko, "Krenko"), named(edgar, "Edgar")],
    });
    assert_eq!(
        named_staple_decks(&sol_ring.deck_ids, state.decks()),
        vec![named(edgar, "Edgar"), named(krenko, "Krenko")],
        "the server's order, the unknown deck left out"
    );
}

#[test]
fn a_staples_deck_chip_opens_that_deck() {
    let mut state = loaded(ranking(), full_profile());
    let deck_id = Uuid::new_v4();
    assert_eq!(
        state.update(Action::OpenDeck(deck_id)),
        [Effect::Navigate(Destination::Deck(deck_id))]
    );
}

#[test]
fn back_goes_to_the_screen_before() {
    let mut state = State::new();
    assert_eq!(
        state.update(Action::Back),
        [Effect::Navigate(Destination::Previous)]
    );
}

#[test]
fn the_sections_follow_the_profile() {
    let state = loaded(ranking(), full_profile());
    assert_eq!(state.sections(), Section::ALL);
    assert!(state.colors().is_some());
    let summary = state.summary().unwrap();
    assert_eq!(summary.decks, "4");
    assert_eq!(state.role_rows().len(), 1);
    assert_eq!(state.role_columns(), BarColumns::All);
    assert_eq!(state.role_tags("ramp"), ["mana-rock"]);
    assert_eq!(state.role_tags("draw"), Vec::<String>::new());
    assert_eq!(state.tag_rows().len(), 1);

    let state = loaded(ranking(), bare_profile(2));
    assert_eq!(
        state.sections(),
        [Section::Summary, Section::Colors],
        "no roles or tags, no chart or table"
    );
    assert_eq!(state.colors(), None, "no cards draws Home's line");
}

#[test]
fn the_staple_rows_combine_and_reset_when_the_panel_goes() {
    let mut state = loaded(ranking(), full_profile());
    assert!(state.shows_staples());
    assert_eq!(
        state.staple_types(),
        [CardType::Creature, CardType::Artifact, CardType::Instant]
    );
    assert_eq!(
        state.staple_colors(),
        [
            StapleColor::Of(Blue),
            StapleColor::Of(Green),
            StapleColor::Colorless
        ]
    );
    let _ = state.update(Action::ToggleType(CardType::Instant));
    assert_eq!(staple_names(&state.matching_staples()), ["Counterspell"]);
    let _ = state.update(Action::ToggleColor(StapleColor::Of(Green)));
    assert_eq!(state.matching_staples(), []);
    assert_eq!(state.staples_message(), Some(NO_STAPLES));
    let _ = state.update(Action::ToggleColor(StapleColor::Of(Green)));
    assert_eq!(state.staple_color(), None, "the picked chip again is All");
    let _ = state.update(Action::ToggleType(CardType::Artifact));
    assert_eq!(state.staple_type(), Some(CardType::Artifact));
    let _ = state.update(Action::TypeAll);
    let _ = state.update(Action::ColorAll);
    assert_eq!(state.matching_staples().len(), 3);
    assert_eq!(state.staples_message(), None);

    let _ = state.update(Action::ToggleType(CardType::Instant));
    let ticket = fetch_ticket(&state.update(Action::SwipeClosed)[0]);
    let _ = state.update(Action::Loaded {
        ticket,
        found: found(ranking(), Some(full_profile())),
    });
    assert_eq!(
        state.staple_type(),
        Some(CardType::Instant),
        "a refetch keeps the panel and its pick"
    );
    let ticket = fetch_ticket(&state.update(Action::SwipeClosed)[0]);
    let _ = state.update(Action::Loaded {
        ticket,
        found: found(ranking(), Some(bare_profile(4))),
    });
    assert!(!state.shows_staples());
    assert_eq!(state.staple_type(), None, "the panel went, so its pick did");
}

#[test]
fn reasons_draw_nothing_without_a_tag_or_color() {
    let none = HttpSuggestionReasons {
        tags: Vec::new(),
        colors: Vec::new(),
    };
    assert_eq!(reasons(&none, 3), None);

    let colors_only = HttpSuggestionReasons {
        tags: Vec::new(),
        colors: vec![HttpColorAffinity {
            color: "R".to_owned(),
            decks: 2,
        }],
    };
    assert_eq!(
        reasons(&colors_only, 3),
        Some(Reasons {
            tags: None,
            colors: vec!["Red, 2 of 3 decks".to_owned()],
        })
    );

    let tags_only = HttpSuggestionReasons {
        tags: vec![HttpSharedTag {
            slug: "treasure".to_owned(),
            role: Some("ramp".to_owned()),
        }],
        colors: vec![HttpColorAffinity {
            color: "C".to_owned(),
            decks: 2,
        }],
    };
    let got = reasons(&tags_only, 3).unwrap();
    assert_eq!(got.tags.unwrap().roles, ["ramp"]);
    assert!(got.colors.is_empty(), "a code outside WUBRG has no line");
}
