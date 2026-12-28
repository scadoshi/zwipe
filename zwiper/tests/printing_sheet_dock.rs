//! The Printings sheet's row of buttons takes its own room under the prices, on one line or two,
//! and the card gives up the height a second line needs.

#[path = "../../components/tests/support/sheet_rows.rs"]
mod sheet_rows;

use sheet_rows::{Row, Want};

const DOCK: &[Row] = &[
    (
        "",
        ".sheet-form-drawer > .bottom-sheet.app-printing-sheet .printing-actions.sheet-dock",
        Want::Has("position: static;"),
        "the buttons sit under the prices, never over them",
    ),
    (
        "",
        ".sheet-form-drawer > .bottom-sheet.app-printing-sheet .printing-actions.sheet-dock",
        Want::Lacks("bottom:"),
        "nothing pins the buttons over the sheet",
    ),
];

const CARD: &[Row] = &[
    (
        "",
        ".printing-sheet-body > .cover-flow",
        Want::Has("flex: 0 1 auto;"),
        "the card's row shrinks for a second line of buttons",
    ),
    (
        "",
        ".printing-sheet-body > .cover-flow .cover-flow-stage",
        Want::Has("flex: 0 1 auto;"),
        "the card shrinks with its row",
    ),
    (
        "",
        ".printing-sheet-body > .printing-info:not(:has(> .card-details-facts))::after",
        Want::Has("height: var(--chip-h);"),
        "a printing with no price holds the prices' line, so the card keeps its size",
    ),
];

#[test]
fn the_buttons_never_cover_the_prices() {
    sheet_rows::check("magic.css", components::MAGIC_CSS, DOCK);
    sheet_rows::check("main.css", include_str!("../assets/main.css"), CARD);
}
