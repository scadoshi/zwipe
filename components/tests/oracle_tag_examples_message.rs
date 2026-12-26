//! On a wide window the examples modal keeps room at its right for the docked details and holds
//! its card at the top. A pile with no card shows only a message, which stands in the middle of
//! the modal instead: a failed load with its Retry, the end, or a tag with no cards.

#[path = "support/sheet_rows.rs"]
mod sheet_rows;

use sheet_rows::{Row, Want};

/// The width from which the details dock beside the card.
const WIDE: &str = "@media (min-width: 900px) {";

const BODY: &str = ".web-examples-body:has(> .web-examples-card :is(.load-failed, .dict-empty))";

const ROWS: &[Row] = &[
    (
        WIDE,
        BODY,
        Want::Has("align-items: stretch;"),
        "the message's column is as tall as the modal's body",
    ),
    (
        WIDE,
        BODY,
        Want::Has("padding-right: var(--space-5);"),
        "no details show beside a message, so their room goes",
    ),
    (
        WIDE,
        BODY,
        Want::Has("padding-bottom: var(--web-dock-panel-bottom);"),
        "the foot keeps the header's height, so the middle is the modal's own",
    ),
    (
        WIDE,
        ".web-examples-card:has(> .dict-empty)",
        Want::Has("justify-content: center;"),
        "a tag with no cards says so in the middle of the column",
    ),
    (
        WIDE,
        ".web-examples-body",
        Want::Lacks("align-items: stretch;"),
        "a card and its loading ghost stay at the top",
    ),
];

#[test]
fn a_message_with_no_card_stands_in_the_middle_of_the_wide_modal() {
    sheet_rows::check("deck_page.css", components::DECK_PAGE_CSS, ROWS);
}
