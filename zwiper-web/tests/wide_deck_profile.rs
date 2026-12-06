//! The wide deck page shows the Profile a phone shows: the same rows, as the first stat panel
//! (the left column's top), folding like the others and open when the page first opens.

const BODY: &str = include_str!("../src/lib/inbound/screens/deck/view/body.rs");
const SECTIONS: &str = include_str!("../src/lib/inbound/screens/deck/view/sections.rs");
const PAGE: &str = include_str!("../src/lib/inbound/screens/deck/view/page.rs");
const SHARED: &str = include_str!("../src/lib/inbound/screens/shared_deck.rs");

#[test]
fn the_profile_is_the_first_stat_panel() {
    let (_, stats) = BODY
        .split_once("stats: rsx! {")
        .unwrap_or_else(|| panic!("the stat panels"));
    let profile = stats
        .find("fold_key: \"Profile\"")
        .unwrap_or_else(|| panic!("a Profile panel: {stats}"));
    for later in [
        "\"Budget\"",
        "\"Tags\"",
        "\"Distributions\"",
        "\"Mana\"",
        "\"Draw odds\"",
    ] {
        let at = stats.find(later).unwrap_or_else(|| panic!("{later}"));
        assert!(profile < at, "Profile comes before {later}");
    }
    assert!(
        stats
            .get(profile..)
            .is_some_and(|rest| rest.contains("ProfileRows { info }")),
        "it holds the phone's rows"
    );
}

#[test]
fn the_phone_and_the_wide_page_share_the_rows() {
    let (_, card) = SECTIONS
        .split_once("pub fn ProfileCard(")
        .unwrap_or_else(|| panic!("the phone's card"));
    let card = card.split_once("\n}").map_or("", |(body, _)| body);
    assert!(card.contains("ProfileRows { info }"), "{card}");
}

#[test]
fn it_opens_open_and_both_decks_hand_it_in() {
    let (_, keys) = BODY
        .split_once("const FOLDED_STATS")
        .unwrap_or_else(|| panic!("the shut panels"));
    let keys = keys.split_once(';').map_or("", |(k, _)| k);
    assert!(!keys.contains("\"Profile\""), "Profile opens open: {keys}");
    assert!(
        PAGE.contains("            info,\n"),
        "the owner's deck hands the Profile in"
    );
    assert!(
        SHARED.contains("info: Some(info.clone()),"),
        "a shared deck hands it in"
    );
}

#[test]
fn until_the_deck_lands_the_profile_ghosts_first_in_its_place() {
    let (_, stats) = BODY
        .split_once("stats: rsx! {")
        .unwrap_or_else(|| panic!("the stat panels"));
    let ghost = stats
        .find("DeckProfileGhost { folded: folded.read().contains(\"Profile\") }")
        .unwrap_or_else(|| panic!("the Profile's ghost, open or shut as the Profile: {stats}"));
    let others = stats
        .find("DeckStatsGhost {}")
        .unwrap_or_else(|| panic!("the stats' ghosts"));
    assert!(
        ghost < others,
        "the Profile's ghost leads the stats' ghosts"
    );
}

#[test]
fn the_profile_ghost_is_its_title_and_four_rows() {
    const GHOST: &str = include_str!("../src/lib/inbound/screens/deck/view/ghost.rs");
    let (_, body) = GHOST
        .split_once("pub fn DeckProfileGhost(")
        .unwrap_or_else(|| panic!("the Profile's ghost"));
    let body = body.split_once("\n}").map_or("", |(b, _)| b);
    assert!(
        body.contains("GhostFold { chars: 7, hint: false, folded,"),
        "a fold titled as wide as Profile, with no ?: {body}"
    );
    assert_eq!(body.matches("GhostInfoRow {").count(), 4, "{body}");
}
