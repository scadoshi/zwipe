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
