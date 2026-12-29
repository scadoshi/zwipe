//! The room around a phone's email address, a deck form's headings, a deck's card groups and
//! Playstyle's Summary counts.

#[path = "support/sheet_rows.rs"]
mod sheet_rows;

use sheet_rows::{Row, Want};

const PHONE: &str = "@media (max-width: 899px) {";

const SCREENS_B_ROWS: &[Row] = &[
    (
        PHONE,
        ".settings-row-value.account-email",
        Want::Has("display: contents;"),
        "on a phone Email's pencil shares the label's line",
    ),
    (
        PHONE,
        ".account-address",
        Want::Has("flex: 1 0 100%;"),
        "the address and its badge take the line under the label",
    ),
    (
        PHONE,
        ".account-address > .long-value > .long-value-cut",
        Want::Has("display: none;"),
        "a phone shows the whole address, never cut",
    ),
];

const BASE_ROWS: &[Row] = &[
    (
        "",
        ".deck-form .form-section + .form-section",
        Want::Has("margin-top: 2.5rem;"),
        "Tags and Targets stand 40px under the section before them",
    ),
    (
        "",
        ".deck-form .form-section + .form-section",
        Want::Lacks("var(--space-5)"),
        "a heading is farther from the section above than from its own fields",
    ),
];

const MAGIC_ROWS: &[Row] = &[
    (
        PHONE,
        ".deck-list-groups > .deck-fold + .deck-fold",
        Want::Has("margin-top: var(--panel-gap);"),
        "a phone's card groups stand as far apart as a wide window's",
    ),
    (
        "",
        ".summary-figures .identity-pips > i + span",
        Want::Has("margin-left: calc(var(--space-2) - var(--pip-gap));"),
        "a Summary count starts 8px after its last symbol",
    ),
];

#[test]
fn the_sheets_keep_the_room() {
    sheet_rows::check(
        "screens-b.css",
        include_str!("../assets/screens/screens-b.css"),
        SCREENS_B_ROWS,
    );
    sheet_rows::check(
        "base.css",
        include_str!("../assets/screens/base.css"),
        BASE_ROWS,
    );
    sheet_rows::check("magic.css", components::MAGIC_CSS, MAGIC_ROWS);
}

/// The app's card list, its ghost and the web's take the groups' room by this class.
#[test]
fn both_card_lists_name_their_groups() {
    let app = include_str!("../../zwiper/src/lib/inbound/screens/deck/card/view.rs");
    let web = include_str!("../../zwiper-web/src/lib/inbound/screens/deck/view/cards_layer.rs");
    assert_eq!(
        app.matches("deck-list-groups").count(),
        2,
        "the app's list and its ghost"
    );
    assert!(
        web.contains("web-deck-cards-list deck-list-groups"),
        "the web's list"
    );
}
