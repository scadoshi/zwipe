//! Where the header floats over the scrolling screens (below the fold, 1240px), a card the
//! keyboard cursor brings into view with `scrollIntoView` lands below the header: each scroll
//! screen keeps the header's height, and room for the cursor's lift and ring, as its scroll
//! padding.

/// The web app's own sheet.
const WEB_CSS: &str = include_str!("../assets/web.css");

/// The cursor's script, which reveals its card with `scrollIntoView`.
const CURSOR_RS: &str = include_str!("../../components/src/deck_cursor.rs");

#[test]
fn a_scroll_screen_keeps_the_floating_headers_height_clear() {
    let (_, block) = WEB_CSS
        .split_once("@media (max-width: 1239px) {\n    .web-scroll-screen {")
        .unwrap();
    let (rule, _) = block.split_once('}').unwrap();
    assert!(
        rule.contains("scroll-padding-top: calc(var(--app-nav-h) + var(--space-2));"),
        "{rule}"
    );
}

#[test]
fn the_floating_header_is_the_screens_top_padding() {
    // The layer, like every screen, starts at the window's top with the header's height above
    // its content; that same height is what the scroll padding keeps clear.
    let (_, block) = WEB_CSS
        .split_once("@media (max-width: 1239px) {\n    .web-cards-layer {")
        .unwrap();
    let (rule, _) = block.split_once('}').unwrap();
    assert!(rule.contains("padding-top: var(--app-nav-h);"), "{rule}");
}

#[test]
fn the_cursor_reveals_with_scroll_into_view() {
    assert!(CURSOR_RS.contains("target.scrollIntoView({ block: 'nearest'"));
}
