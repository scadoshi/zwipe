//! The featured strip's cards keep one width whatever their count, so the strip's height holds
//! when a card joins or leaves, and a third card scrolls rather than shrinking the rest.

/// The body of the stylesheet's `.deck-featured-card` rule.
#[expect(
    clippy::expect_used,
    reason = "a test helper: a stylesheet without the rule fails the test"
)]
fn card_rule() -> &'static str {
    let css = include_str!("../assets/screens/screens-b.css");
    let start = css
        .find("\n.deck-featured-card {")
        .expect("screens-b.css has a .deck-featured-card rule");
    let body = &css[start..];
    &body[..body.find('}').expect("the rule closes")]
}

#[test]
fn a_featured_card_never_grows_or_shrinks_with_the_count() {
    let rule = card_rule();
    assert!(
        rule.contains("flex: 0 0 min(14rem, calc((100% - 2 * var(--space-2)) / 2.25));"),
        "two cards and a quarter of a third share the row on any phone (up to 14rem), neither growing nor shrinking: {rule}"
    );
    assert!(
        !rule.contains("transition: flex-grow"),
        "no width share to ease when a card joins: {rule}"
    );
}

#[test]
fn a_third_card_peeks_in_so_the_row_reads_as_more_and_every_stop_is_a_card_start() {
    // At 390px each card is 152px and the third shows its first 50px or so. Past the cap (a
    // narrow window), more of the third shows.
    let rule = card_rule();
    assert!(rule.contains("scroll-snap-align: start;"), "{rule}");
    assert!(
        rule.contains("/ 2.25)"),
        "two and a quarter cards to the row: {rule}"
    );
}
