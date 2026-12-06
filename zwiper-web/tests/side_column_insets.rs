//! The card's stats column on a wide window, a stack of panels with no frame of its own, scrolls
//! in a box from the nav's rule to the window's foot (the footer's top once it shows), so its
//! panels leave at an edge instead of being cut off in the open. The details panel, one framed
//! card with the docks under it, keeps its inset and its room above the docks.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers: a missing rule fails the test"
)]

/// The web app's own sheet.
const WEB_CSS: &str = include_str!("../assets/web.css");

/// The declarations of the first rule whose selector is exactly `selector`, at an indent of four
/// spaces, as the media blocks' rules sit.
fn rule(selector: &str) -> &'static str {
    let (_, rest) = WEB_CSS.split_once(&format!("\n    {selector} {{")).unwrap();
    rest.split_once("\n    }").unwrap().0
}

/// The value the declarations give `property`.
fn value<'css>(css: &'css str, property: &str) -> &'css str {
    let (_, rest) = css.split_once(&format!("\n        {property}: ")).unwrap();
    rest.split_once(';').unwrap().0
}

#[test]
fn the_stats_column_scrolls_from_the_nav_rule_to_the_window_foot() {
    let column = rule(".web-card-stats.web-swipe-stats");
    assert_eq!(value(column, "top"), "var(--web-nav-h, 4.7rem)");
    assert_eq!(
        value(column, "max-height"),
        "calc(100dvh - var(--web-nav-h, 4.7rem))"
    );
    assert!(
        !column.contains("var(--web-dock-panel-bottom)"),
        "no room for a dock: {column}"
    );
}

#[test]
fn the_footer_rise_ends_the_stats_column_at_the_footer() {
    // The rise reads the panel insets; the column's make it end at the footer's top.
    let column = rule(".web-card-stats.web-swipe-stats");
    assert_eq!(
        value(column, "--web-dock-panel-top"),
        "var(--web-nav-h, 4.7rem)"
    );
    assert_eq!(value(column, "--web-dock-panel-bottom"), "0px");
    assert_eq!(value(column, "--web-dock-panel-reach"), "0px");
    assert!(WEB_CSS.contains(
        ".web-scroll-screen .web-card-stats {\n            animation: web-dock-panel-rise"
    ));
}

#[test]
fn the_stats_columns_first_panel_is_level_with_the_details_panel() {
    let column = rule(".web-card-stats.web-swipe-stats");
    // The drawer's top is the nav's height and a space-3 (web.css's sheets on a wide window).
    assert!(WEB_CSS.contains(
        "--sheet-drawer-top: round(calc(var(--web-nav-h, 4.7rem) + var(--space-3)), 1px);"
    ));
    assert_eq!(
        value(column, "padding"),
        "var(--space-3) var(--space-2) var(--space-4)"
    );
}

#[test]
fn the_details_panel_keeps_its_inset_and_dock_room() {
    let panel = rule(".web-swipe-details,\n    .web-examples-details");
    assert_eq!(
        value(panel, "top"),
        "calc(var(--web-dock-panel-top) - var(--web-dock-panel-reach))"
    );
    assert!(value(panel, "max-height").contains("var(--web-dock-panel-bottom)"));
}

#[test]
fn reduced_motion_keeps_the_stats_columns_footer_rise() {
    assert!(WEB_CSS.contains(
        "> :not(.web-swipe-details, .web-examples-details, .web-card-stats) {\n        animation: none;"
    ));
}
