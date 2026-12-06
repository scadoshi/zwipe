//! The wide stats column (the card page, Add, Remove, swipe select) scrolls with no bar showing.

const WEB: &str = include_str!("../assets/web.css");

#[test]
fn the_stats_column_hides_its_scroll_bar() {
    assert!(
        WEB.contains(
            ".web-card-stats {\n    scrollbar-width: none;\n    -ms-overflow-style: none;\n}"
        ),
        "no bar in Firefox"
    );
    assert!(
        WEB.contains(".web-card-stats::-webkit-scrollbar {\n    display: none;\n}"),
        "no bar in Chrome and Safari"
    );
    assert!(
        WEB.contains("overflow-y: auto;\n        overscroll-behavior: contain;"),
        "it still scrolls"
    );
}
