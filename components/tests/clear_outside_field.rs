//! A field's clear × sits outside the field's box, immediately to its right, never inside it: the
//! kit's clear wrap puts it in a column of its own, and no sheet zwipe or zwipe.net loads lays a
//! clear over its field, pins it inside the field's cell or pads the field to make room for it.
//! orangui holds its own sheets with the same check.

#[path = "support/clear_outside.rs"]
mod clear_outside;

/// Every sheet the web, the app and zwipe.net load from zwipe's own source, and the kit's.
const SHEETS: [(&str, &str); 15] = [
    ("orangui COMPONENTS_CSS", orangui::COMPONENTS_CSS),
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

/// Known exceptions: sheet, selector, property, and why. Each must still break the rule, so a
/// fixed one fails until it leaves this list.
const ALLOWED: [(&str, &str, &str, &str); 2] = [
    (
        "filter.css",
        ".card-filter-accordion .filter-sub > .label-row > :is(.chip-xs, .btn-action, .clear-x)",
        "position",
        "the Filter row layout (S163) is rebuilding these rows with the × outside; until it lands a label's picks × rides over its field",
    ),
    (
        "filter.css",
        ".card-filter-accordion .filter-sub:has(> .label-row > :is(.chip-xs:not(.label-chip-folded, .label-chip-held), .btn-action, .clear-x:not(.clear-x-held))) > .input-clear-wrap > :first-child",
        "padding-right",
        "the same Filter rows make room in the field for that ×, until S163 lands",
    ),
];

#[test]
fn every_field_clear_sits_outside_its_box() {
    for (sheet, css) in SHEETS {
        assert!(
            !css.trim().is_empty(),
            "{sheet} is empty, so the check would pass on nothing"
        );
    }
    let found = clear_outside::misses(&SHEETS);
    let listed = |miss: &clear_outside::Miss| {
        ALLOWED.iter().any(|(sheet, selector, property, _)| {
            miss.0 == *sheet && miss.1 == *selector && miss.2 == *property
        })
    };
    let off: Vec<clear_outside::Miss> =
        found.iter().filter(|miss| !listed(miss)).cloned().collect();
    clear_outside::check(&off);
    let stale: Vec<&str> = ALLOWED
        .iter()
        .filter(|(sheet, selector, property, _)| {
            !found
                .iter()
                .any(|m| m.0 == *sheet && m.1 == *selector && m.2 == *property)
        })
        .map(|(_, selector, _, _)| *selector)
        .collect();
    assert!(
        stale.is_empty(),
        "allowed entries that no longer break the rule; drop them: {stale:?}"
    );
}

#[test]
fn the_kit_wrap_gives_the_clear_its_own_column() {
    let off = clear_outside::kit_layout_misses(orangui::COMPONENTS_CSS);
    assert!(off.is_empty(), "{}", off.join("\n"));
}

#[test]
fn the_check_catches_a_clear_inside_its_field() {
    clear_outside::catches_planted_clears();
}
