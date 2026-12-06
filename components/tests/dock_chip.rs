//! A word in an action dock, the deck page's Cards, is a chip centered on the icons with half
//! the kit chip's side padding, in the app's sheet and the web's alike.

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
fn a_dock_chip_sits_centered_with_tight_sides() {
    for css in [APP, WEB] {
        let chip = rule(css, ".action-dock > .dock-chip");
        assert!(chip.contains("align-self: center;"), "{chip}");
        assert!(chip.contains("padding-inline: var(--space-1);"), "{chip}");
    }
}
