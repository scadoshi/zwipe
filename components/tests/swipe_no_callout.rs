//! A held finger on a card that swipes starts a drag: the kit's screen rules turn off the
//! long-press image menu and text selection there, for the app and the web alike.

#[test]
fn swiped_cards_have_no_long_press_menu() {
    let css = components::SCREENS_CSS;
    let at = css
        .find(
            "-webkit-touch-callout: none;\n    -webkit-user-select: none;\n    user-select: none;",
        )
        .unwrap_or_else(|| panic!("the no-callout rule"));
    let head = css.get(..at).unwrap_or_default();
    let selectors = head
        .get(head.rfind("*/").unwrap_or_default()..)
        .unwrap_or_default();
    for card in [
        ".swipe-stack-card,",
        ".swipe-stack-card img,",
        ".cover-flow-card,",
        ".cover-flow-card img,",
        ".deck-featured-card,",
        ".deck-featured-card img {",
    ] {
        assert!(selectors.contains(card), "{card} in {selectors}");
    }
}
