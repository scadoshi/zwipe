//! No freehand button sizes: every button and chip in zwipe's sheets stands at a step of orangui's
//! button scale (`--control-sm`, `--control-md`, `--control-lg`), and the step brings its corner
//! and side padding. A rule whose subject is a button may set its height, min-height, padding or
//! corner only to `0`, `auto` or a scale token, and `--control-h` or a name standing for a step is
//! only ever set to a scale token. orangui holds its own sheets with the same check.
//!
//! A button is any class in the kit's shadow rule, the one list of everything that can be pressed,
//! plus zwipe's own pressable classes. A rule's subject is the last compound of its selector with
//! `:not()`, `:where()` and `:has()` taken out; a `::before` or `::after` is a hit area or a mark,
//! not the button.

#![expect(clippy::expect_used, reason = "a test: a missing shadow rule fails it")]

#[path = "support/button_scale.rs"]
mod button_scale;

use button_scale::{Allowed, buttons, help_misses, misses};

/// Every sheet the web, the app and zwipe.net load from zwipe's own source.
const SHEETS: [(&str, &str); 14] = [
    ("card_lift.css", include_str!("../assets/card_lift.css")),
    ("deck_page.css", include_str!("../assets/deck_page.css")),
    ("filter.css", include_str!("../assets/filter.css")),
    ("fonts.css", include_str!("../assets/fonts.css")),
    ("guides.css", include_str!("../assets/guides.css")),
    ("magic.css", include_str!("../assets/magic.css")),
    (
        "screens/base.css",
        include_str!("../assets/screens/base.css"),
    ),
    (
        "screens/components.css",
        include_str!("../assets/screens/components.css"),
    ),
    (
        "screens/screens-a.css",
        include_str!("../assets/screens/screens-a.css"),
    ),
    (
        "screens/screens-b.css",
        include_str!("../assets/screens/screens-b.css"),
    ),
    (
        "zwiper-web web.css",
        include_str!("../../zwiper-web/assets/web.css"),
    ),
    (
        "zwiper main.css",
        include_str!("../../zwiper/assets/main.css"),
    ),
    (
        "zwiper dx-components-theme.css",
        include_str!("../../zwiper/assets/dx-components-theme.css"),
    ),
    (
        "zite style.css",
        include_str!("../../zite/assets/style.css"),
    ),
];

/// zwipe's pressable classes the kit's shadow rule doesn't list.
const ZWIPE_BUTTONS: [&str; 4] = ["action-dock-btn", "match-btn", "clear-x", "btn-icon"];

/// Known exceptions: sheet, selector, property, and why. Each must still break the rule, so a
/// fixed one fails until it leaves this list.
const ALLOWED: [Allowed; 4] = [
    (
        "filter.css",
        ".match-btn",
        "padding-block",
        "a long card name wraps in the search pane, and the block padding keeps its lines off the edges; min-height holds the md step",
    ),
    (
        "magic.css",
        ".chip:has(i.ms.ms-cost)",
        "padding",
        "a pip chip draws its ring inset with no border, so 1px more than the sm padding keeps it as wide as a bordered chip",
    ),
    (
        "magic.css",
        ".card-proxy .chip",
        "padding",
        "a chip printed on the card proxy art, sized in em so it scales with the card",
    ),
    (
        "magic.css",
        ".card-proxy .chip",
        "border-radius",
        "a chip printed on the card proxy art, sized in em so it scales with the card",
    ),
];

#[test]
fn every_button_stands_on_the_scale() {
    let mut buttons = buttons(orangui::COMPONENTS_CSS);
    assert!(
        buttons.len() > 10,
        "the kit's shadow rule lists the pressable classes: {buttons:?}"
    );
    buttons.extend(ZWIPE_BUTTONS.map(str::to_string));
    button_scale::check(&misses(&SHEETS, &buttons), &ALLOWED);
}

#[test]
fn every_help_button_is_sm() {
    let mut sheets = SHEETS.to_vec();
    sheets.extend([
        ("orangui components.css", orangui::COMPONENTS_CSS),
        (
            "zite style.css",
            include_str!("../../zite/assets/style.css"),
        ),
    ]);
    let off: Vec<String> = help_misses(&sheets)
        .iter()
        .map(|(sheet, selector, property, value)| {
            format!("{sheet}: {selector} {{ {property}: {value} }}")
        })
        .collect();
    assert!(
        off.is_empty(),
        "every ? help button is sm (26px), a page title's and a drawer header's included:\n{}",
        off.join("\n")
    );
}

#[test]
fn the_check_catches_a_freehand_size() {
    button_scale::catches_planted_sizes();
}
