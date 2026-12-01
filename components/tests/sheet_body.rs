//! A sheet's or drawer's body is the sheet's own panel color, not the kit's sunken body, so its
//! title bar and body read as one panel split only by the rule under the title. What paints to
//! match the body (the theme sheets' sticky search bar) takes the sheet's color too.

const SCREENS: &str = include_str!("../assets/screens/screens-a.css");

#[test]
fn a_sheet_s_body_is_the_sheet_s_own_color() {
    assert!(
        SCREENS.contains(".sheet-content {\n    background-color: transparent;\n}"),
        "the body lets the sheet's color through"
    );
    assert!(
        SCREENS.contains(
            ".bottom-sheet .theme-search-bar {\n    background-color: var(--bg-primary);\n}"
        ),
        "the sticky search bar matches the body"
    );
}
