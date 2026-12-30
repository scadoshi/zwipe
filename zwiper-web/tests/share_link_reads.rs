//! The deck page's share link outlasts a profile read that was sent before the link changed.

const PAGE: &str = include_str!("../src/lib/inbound/screens/deck/view/mod.rs");

#[test]
fn a_link_changed_during_the_profile_s_read_stays() {
    let (before, after) = PAGE
        .split_once(".fetch_deck_profile(deck_id, &s)")
        .expect("the profile's read");
    assert!(
        before.contains("let before = *share_token.peek();"),
        "the link as the read goes out"
    );
    let (checked, _) = after
        .split_once("share_token.set(loaded.share_token);")
        .expect("the link is taken from the reply");
    assert!(
        checked.contains("*share_token.peek() == before"),
        "{checked}"
    );
    assert_eq!(
        PAGE.matches("share_token.set(loaded.share_token)").count(),
        1,
        "a second place takes the link unchecked"
    );
}
