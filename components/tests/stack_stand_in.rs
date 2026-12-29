//! A phone's deck stack is drawn as it mounts and only then skips its paint off the screen, so it
//! stands in at the height it was drawn at and a deck scrolled back to its place shows the same
//! cards there.

#![expect(clippy::panic, reason = "test helpers: a missing rule fails the test")]

use components::MAGIC_CSS;

/// The body of the stylesheet rule that opens with `head`, up to the first `}`.
fn rule(head: &str) -> &'static str {
    let (_, rest) = MAGIC_CSS
        .split_once(&format!("\n{head} {{"))
        .unwrap_or_else(|| panic!("no rule {head}"));
    rest.split_once('}').map_or(rest, |(body, _)| body)
}

#[test]
fn a_stack_is_drawn_before_it_may_skip() {
    let stack = rule(".deck-stacks.deck-stacks-touch .deck-stack");
    assert!(
        !stack.contains("content-visibility"),
        "a stack that mounts skipping has no height of its own yet: {stack}"
    );
    assert!(
        stack.contains("animation: deck-stack-skip 1ms 0.1s forwards;"),
        "{stack}"
    );
}

#[test]
fn a_drawn_stack_skips_off_the_screen_at_the_height_it_had() {
    let skip = rule("@keyframes deck-stack-skip");
    assert!(skip.contains("content-visibility: auto;"), "{skip}");
    let stack = rule(".deck-stacks.deck-stacks-touch .deck-stack");
    assert!(stack.contains("contain-intrinsic-size: auto "), "{stack}");
}

#[test]
fn no_card_in_a_stack_anchors_the_scroll() {
    let stacks = rule(".deck-stacks.deck-stacks-columns.deck-stacks-touch");
    assert!(
        stacks.contains("overflow-anchor: none;"),
        "WebKit scrolls the page after a card that is being dealt: {stacks}"
    );
}
