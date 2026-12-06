//! A word in an action dock, the deck page's Cards, is the kit's word button with a space-1 side
//! padding, in the app's sheet and the web's alike, and no dock draws a word in a chip.

#![expect(clippy::panic, reason = "a test: a missing rule fails the test")]

const APP: &str = include_str!("../assets/screens/base.css");
const WEB: &str = include_str!("../../zwiper-web/assets/sheets/07-screens.css");

/// The declarations of the rule whose selector is exactly `selector` in `css`.
fn rule<'css>(css: &'css str, selector: &str) -> &'css str {
    let (_, rest) = css
        .split_once(&format!("\n{selector} {{"))
        .unwrap_or_else(|| panic!("a rule for {selector}"));
    rest.split_once('}').unwrap_or_else(|| panic!("its end")).0
}

#[test]
fn a_dock_word_has_tight_sides() {
    for css in [APP, WEB] {
        let word = rule(css, ".action-dock > .dock-word");
        assert!(word.contains("padding-inline: var(--space-1);"), "{word}");
        assert!(!css.contains("dock-chip"), "the chip look is gone");
    }
}
