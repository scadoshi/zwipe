//! A deck row led by its art floats the art in its corner, and the name, pips and chips run
//! beside it, then under it at the row's full width, keeping the row's 8px gaps beside and
//! under the art and between the chips. Set rows and rows without art keep their flex line.

#![expect(clippy::panic, reason = "a test: a missing rule fails the test")]

const CSS: &str = include_str!("../assets/screens/components.css");

/// The declarations of the rule whose selector is exactly `selector`.
fn rule(selector: &str) -> &'static str {
    let (_, rest) = CSS
        .split_once(&format!("\n{selector} {{"))
        .unwrap_or_else(|| panic!("a rule for {selector}"));
    rest.split_once('}').unwrap_or_else(|| panic!("its end")).0
}

const LED: &str = ".deck-list-row:has(> :is(.deck-row-art-img, .skeleton-deck-list-art))";

#[test]
fn the_art_floats_with_the_row_gap_beside_and_under_it() {
    let art = rule(".deck-list-row > :is(.deck-row-art-img, .skeleton-deck-list-art)");
    assert!(art.contains("float: left;"), "{art}");
    assert!(
        art.contains("margin-right: var(--space-2);"),
        "8px beside: {art}"
    );
    let strut = rule(&format!("{LED} > .deck-row-text::before"));
    assert!(
        strut.contains("font-size: 0.75rem;") && strut.contains("padding: 0.2rem 0;"),
        "the first line is a chip line tall, so the line under the art starts the same way on every row: {strut}"
    );
    assert!(
        rule(LED).contains("display: flow-root;"),
        "the row holds its float"
    );
}

#[test]
fn the_chips_keep_the_row_gaps_as_one_wrapping_line() {
    let text = rule(&format!("{LED} > .deck-row-text"));
    assert!(text.contains("display: block;"), "{text}");
    assert!(
        text.contains("margin: calc(-1 * var(--space-1)) 0;"),
        "{text}"
    );
    let chips = rule(&format!("{LED} .deck-row-chips > *"));
    assert!(
        chips.contains("margin: var(--space-1) var(--space-2) var(--space-1) 0;"),
        "8px between chips and between lines: {chips}"
    );
    let name = rule(&format!("{LED} .deck-list-name"));
    assert!(
        name.contains("display: inline;"),
        "a long name wraps beside the art: {name}"
    );
}
