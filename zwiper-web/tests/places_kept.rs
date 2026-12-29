//! Back to Sets, a set's page and the card search's results finds each scrolled where it was, on
//! the web and in the app: Sets keeps its list's place, and a page whose grid gives way to a
//! swipe pile keeps the grid's. Back to Home, Activity and Playstyle, and
//! to the web app's Guides, a guide and a card, finds the page where it was too.

/// Both clients' Sets screens and set pages, one file each.
const SETS: [&str; 2] = [
    include_str!("../src/lib/inbound/screens/sets.rs"),
    include_str!("../../zwiper/src/lib/inbound/screens/sets.rs"),
];

/// Both clients' card search results.
const SEARCH: [&str; 2] = [
    include_str!("../src/lib/inbound/screens/search.rs"),
    include_str!("../../zwiper/src/lib/inbound/screens/card/search.rs"),
];

#[test]
fn sets_keeps_its_place_once_the_list_is_in() {
    for source in SETS {
        assert!(source.contains(r#"const LIST_SCROLLERS: [&str; 1] = [".set-list"];"#));
        assert!(
            source
                .contains(r#"use_kept_scroll("set-list scroll", &LIST_SCROLLERS, listed.into());"#)
        );
    }
}

#[test]
fn a_grid_that_swaps_for_a_pile_keeps_its_place() {
    for source in SETS.into_iter().chain(SEARCH) {
        assert!(source.contains("use_grid_place(scroll, swiping);"));
    }
}

#[test]
fn guides_keeps_its_place() {
    let source = include_str!("../src/lib/inbound/screens/guides.rs");
    assert!(source.contains(r#"const INDEX_SCROLLERS: [&str; 1] = [".guide-list"];"#));
    assert!(
        source.contains(r#"use_kept_scroll("guides scroll", &INDEX_SCROLLERS, listed.into());"#)
    );
}

#[test]
fn the_other_long_pages_keep_their_place_once_they_load() {
    let home = [
        include_str!("../src/lib/inbound/screens/home/mod.rs"),
        include_str!("../../zwiper/src/lib/inbound/screens/home.rs"),
    ];
    for source in home {
        assert!(source.contains(r#"const HOME_SCROLLERS: [&str; 1] = [".home-page"];"#));
        assert!(
            source.contains(r#"use_kept_scroll("home scroll", &HOME_SCROLLERS, listed.into());"#)
        );
    }
    for (source, name, anchor) in [
        (
            include_str!("../src/lib/inbound/screens/activity/mod.rs"),
            "activity",
            "web-activity",
        ),
        (
            include_str!("../../zwiper/src/lib/inbound/screens/activity/mod.rs"),
            "activity",
            "app-activity",
        ),
        (
            include_str!("../src/lib/inbound/screens/playstyle/mod.rs"),
            "playstyle",
            "web-playstyle",
        ),
        (
            include_str!("../../zwiper/src/lib/inbound/screens/playstyle.rs"),
            "playstyle",
            "app-playstyle",
        ),
        (
            include_str!("../src/lib/inbound/screens/guides.rs"),
            "guide",
            "guide-page",
        ),
        (
            include_str!("../src/lib/inbound/screens/card/mod.rs"),
            "card",
            "web-card-page",
        ),
    ] {
        let scrollers = format!("{}_SCROLLERS", name.to_uppercase());
        assert!(
            source.contains(&format!(r#"const {scrollers}: [&str; 1] = [".{anchor}"];"#)),
            "{anchor}"
        );
        assert!(
            source.contains(&format!(
                r#"use_kept_scroll("{name} scroll", &{scrollers}, listed.into());"#
            )),
            "{anchor}"
        );
    }
}

#[test]
fn a_guide_opened_from_another_starts_over() {
    let source = include_str!("../src/lib/inbound/screens/guides.rs");
    assert!(source.contains("Remount { id: slug.clone(), Guide { slug } }"));
}

/// Both clients' Commanders screens, each with the file that deals its Suggested list.
const COMMANDERS: [(&str, &str, &str); 2] = [
    (
        "web-commanders",
        include_str!("../src/lib/inbound/screens/commanders/screen.rs"),
        include_str!("../src/lib/inbound/screens/playstyle/suggestions.rs"),
    ),
    (
        "commanders-lists",
        include_str!("../../zwiper/src/lib/inbound/screens/commanders/mod.rs"),
        include_str!("../../zwiper/src/lib/inbound/screens/commanders/suggested.rs"),
    ),
];

#[test]
fn commanders_keeps_its_place_once_both_lists_are_in() {
    for (anchor, screen, suggested) in COMMANDERS {
        assert!(
            screen.contains(&format!(
                r#"const COMMANDERS_SCROLLERS: [&str; 1] = [".{anchor}"];"#
            )),
            "{anchor}"
        );
        assert!(
            screen.contains(
                r#"use_kept_scroll("commanders scroll", &COMMANDERS_SCROLLERS, listed.into());"#
            ),
            "{anchor}"
        );
        let listed = screen
            .split_once("let listed = use_memo(")
            .and_then(|(_, rest)| rest.split_once(';'))
            .map_or_default(|(memo, _)| memo);
        assert!(
            listed.contains("oading") && listed.contains("settled"),
            "{anchor} waits for both lists: {listed}"
        );
        assert!(suggested.contains(r#"use_kept("suggested more open", || false)"#));
    }
}

#[test]
fn commanders_keeps_the_rows_show_more_opened() {
    for source in [
        include_str!("../src/lib/inbound/screens/commanders/maybeboard.rs"),
        include_str!("../../zwiper/src/lib/inbound/screens/commanders/mod.rs"),
    ] {
        assert!(source.contains(r#"use_kept("maybeboard more", MorePage::new);"#));
        assert!(source.contains("if !first_view.replace(false) {"));
    }
}

#[test]
fn a_shared_deck_keeps_its_place_and_controls() {
    let source = include_str!("../src/lib/inbound/screens/shared_deck.rs");
    assert!(source.contains(
        r#"const SHARED_DECK_SCROLLERS: [&str; 2] = [".deck-profile-page", ".web-deck-cards-view"];"#
    ));
    for slot in [
        "scroll",
        "group_by",
        "filter",
        "boards",
        "show_zone",
        "show_tokens",
        "flagged_only",
        "show_art",
        "view",
        "collapsed",
        "selected",
        "face",
        "faces",
        "folded",
    ] {
        assert!(
            source.contains(&format!(r#""shared-deck {slot}""#)),
            "{slot}"
        );
    }
    assert!(source.contains("use_context_provider(|| KeptChips(KEPT_CHIPS));"));
    // One view through the load: a second would mount before the first lets go of what it took.
    assert_eq!(source.matches("rsx! { SharedDeckView {").count(), 1);
    for handed in ["kept_folded: folded,", "kept_side_fits: side_fits,"] {
        assert_eq!(
            source.matches(handed).count(),
            2,
            "the ghosts and the deck take {handed}"
        );
    }
}

#[test]
fn a_shared_deck_scrolls_back_once_it_is_in_its_currency() {
    let source = include_str!("../src/lib/inbound/screens/shared_deck.rs");
    assert!(source.contains("let laid_out = use_memo(move || seeded_for.read().is_some());"));
    let scroll = source
        .split_once(r#""shared-deck scroll","#)
        .and_then(|(_, rest)| rest.split_once(')'))
        .map_or_default(|(args, _)| args);
    assert!(
        scroll.contains("&SHARED_DECK_SCROLLERS") && scroll.contains("laid_out.into("),
        "{scroll}"
    );
    assert!(source.contains("let mut currency = use_signal(PriceCurrency::default);"));
}

#[test]
fn a_shared_deck_opened_from_another_starts_over() {
    let source = include_str!("../src/lib/inbound/screens/shared_deck.rs");
    assert!(
        source
            .contains("Remount { id: token.clone(), SharedDeckPage { owner, slug, token, view } }")
    );
}

#[test]
fn a_shared_deck_keeps_the_card_a_visitor_opened_in_a_stack() {
    let source = include_str!("../src/lib/inbound/screens/shared_deck.rs");
    for slot in ["reveal", "details_open"] {
        assert!(
            source.contains(&format!(r#"use_kept("shared-deck {slot}""#)),
            "{slot}"
        );
    }
}
