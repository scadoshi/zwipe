//! Declarations in the app's sheet that guard a fixed bug. The sheet has one table of rows, and
//! one test checks every row of it.

#[path = "../../components/tests/support/sheet_rows.rs"]
mod sheet_rows;

use sheet_rows::{Row, Want};

const MAIN_ROWS: &[Row] = &[
    (
        "",
        ".app-nav .nav-wrapper {",
        Want::Has("border-bottom: 1px solid var(--border-primary);"),
        "a full-bleed line sets the header apart from the page",
    ),
    (
        "",
        ".swipe-stack",
        Want::Has("touch-action: none;"),
        "893771805: Android never takes a vertical swipe as a pan and cancels it",
    ),
    (
        "",
        ".card-page-list",
        Want::Has("gap: var(--card-page-list-gap);"),
        "d2a65b30b: the results column names its gap",
    ),
    (
        "",
        ".screen > .app-nav ~ .screen-content.card-page-list::before",
        Want::Has("margin-bottom: calc(-1 * var(--card-page-list-gap));"),
        "d2a65b30b: the column's gap never opens under the header spacer",
    ),
    (
        "",
        ".card-page",
        Want::Has("gap: var(--card-page-gap);"),
        "4cf564de3: the card page names its gap",
    ),
    (
        "",
        ".screen > .app-nav ~ .screen-content.card-page::before",
        Want::Has("margin-bottom: calc(-1 * var(--card-page-gap));"),
        "4cf564de3: the page's gap never opens under the header spacer",
    ),
    (
        "",
        ".card-page",
        Want::Lacks("justify-content"),
        "the card page starts at its title: a centered column taller than the screen hides it",
    ),
];

#[test]
fn the_app_sheet_keeps_its_guarded_rules() {
    sheet_rows::check("main.css", include_str!("../assets/main.css"), MAIN_ROWS);
}
