//! What opens over the page takes the strong border, `--border-primary`: the card search
//! dropdown and its unselected chips, the filter drawer and the web's large modal, and the nav
//! bar's bottom edge and its folded menu on the web and in the app. Chips elsewhere keep the
//! kit's soft border.

#![expect(clippy::panic, reason = "a test helper: a missing rule fails the test")]

const MAGIC: &str = include_str!("../../components/assets/magic.css");
const FILTER: &str = include_str!("../../components/assets/filter.css");
const WEB: &str = include_str!("../assets/web.css");
const APP: &str = include_str!("../../zwiper/assets/main.css");

/// The declarations of the first rule whose selector line is exactly `selector` (with its indent).
fn rule<'css>(sheet: &'css str, selector: &str) -> &'css str {
    let head = format!("\n{selector} {{");
    let (_, rest) = sheet
        .split_once(head.as_str())
        .unwrap_or_else(|| panic!("no rule for {selector}"));
    let (body, _) = rest
        .split_once('}')
        .unwrap_or_else(|| panic!("no end for {selector}"));
    body
}

const STRONG: &str = "var(--border-primary)";

#[test]
fn the_card_search_dropdown_and_its_chips_take_the_strong_border() {
    assert!(rule(MAGIC, ".card-search-drop").contains("border: 1px solid var(--border-primary);"));
    assert!(rule(MAGIC, ".card-search-drop .chip-unselected").contains(STRONG));
}

#[test]
fn the_filter_drawer_and_the_large_modal_take_the_strong_border() {
    assert!(
        FILTER.contains(
            "border: 1px solid var(--border-primary);\n        box-shadow: var(--shadow-lg);"
        ),
        "the filter drawer's edge"
    );
    assert!(
        rule(WEB, "    .screen.web-large-modal")
            .contains("border: 1px solid var(--border-primary);")
    );
}

#[test]
fn the_nav_bar_and_its_folded_menu_take_the_strong_border() {
    assert!(
        rule(WEB, "    .web-app-nav .nav-wrapper").contains(STRONG),
        "web nav bar"
    );
    assert!(
        rule(WEB, "    .web-app-nav .nav-panel-open").contains(STRONG),
        "web folded menu"
    );
    assert!(
        rule(APP, ".app-nav .nav-wrapper").contains(STRONG),
        "app nav bar"
    );
    assert!(
        rule(APP, ".app-nav .nav-panel-open").contains(STRONG),
        "app folded menu"
    );
    assert!(
        rule(
            APP,
            ".screen.header-collapsed:not(:has(> .app-nav .nav-panel-open))::before"
        )
        .contains(STRONG),
        "app collapsed header"
    );
}
