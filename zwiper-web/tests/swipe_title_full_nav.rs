//! From the full header up (1240px) a swipe screen's title sits on the line over its card, with
//! the From row where it has one, not alone at the window's top left until the stats column
//! (1280px).

const ADD: &str = include_str!("../src/lib/inbound/screens/deck/cards/add.rs");
const REMOVE: &str = include_str!("../src/lib/inbound/screens/deck/cards/remove.rs");
const SELECT: &str = include_str!("../src/lib/inbound/cards/swipe_select.rs");
const WEB: &str = include_str!("../assets/web.css");

#[test]
fn the_title_joins_the_from_row_from_the_full_header_up() {
    for (screen, source) in [("Add", ADD), ("Remove", REMOVE), ("Swipe select", SELECT)] {
        assert!(
            source.contains("let titled = use_min_width(FULL_NAV_PX);"),
            "{screen}"
        );
        assert!(
            source.contains("titled: titled(),"),
            "{screen}: the From row carries the title"
        );
        assert!(
            source.contains("if !titled() {"),
            "{screen}: the corner title only below the full header"
        );
        assert!(!source.contains("titled: column()"), "{screen}");
    }
}

#[test]
fn below_the_stats_column_the_title_line_sits_in_the_card_column() {
    let (_, rule) = WEB
        .split_once("@media (min-width: 1240px) and (max-width: 1279px) {\n    .form-container > .web-screen-chips {")
        .unwrap_or_else(|| panic!("the 1240-1279 rule"));
    let (rule, _) = rule.split_once('}').unwrap_or_else(|| panic!("its end"));
    assert!(rule.contains("position: static;"), "{rule}");
    assert!(
        rule.contains("padding: 0 var(--space-4);"),
        "the From row's inset: {rule}"
    );
}
