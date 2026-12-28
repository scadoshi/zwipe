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
