//! The wide stats column and the docked details panel (the card page, Add, Remove, swipe select) scroll with no bar showing.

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

#[test]
fn the_details_panel_hides_its_scroll_bar() {
    let body = ":is(.web-swipe-details, .web-examples-details) .card-details-panel > .panel-body";
    assert!(
        WEB.contains(&format!(
            "{body} {{\n    scrollbar-width: none;\n    -ms-overflow-style: none;\n}}"
        )),
        "no bar in Firefox"
    );
    assert!(
        WEB.contains(&format!(
            "{body}::-webkit-scrollbar {{\n    display: none;\n}}"
        )),
        "no bar in Chrome and Safari"
    );
}
