//! Back to Sets, a set's page and the card search's results finds each scrolled where it was, on
//! the web and in the app: Sets keeps its list's place, and a page whose grid gives way to a
//! swipe pile keeps the grid's. Back to the web app's Guides finds its list where it was too.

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
