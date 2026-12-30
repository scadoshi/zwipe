//! The waiting box on Cuts keeps its own height on every phone.

/// The rule that holds a reason to two lines on a short phone, as the shipped sheet has it.
const SCREENS: &str = include_str!("../assets/screens/screens-b.css");

/// The waiting box carries the reason's text class, and its three gray lines are taller than two
/// lines of a reason: held to them, the last gray line runs over the gray thumbs.
#[test]
fn a_short_phone_shortens_a_reason_and_never_the_waiting_box() {
    let rules: Vec<&str> = SCREENS
        .split('}')
        .filter(|rule| rule.contains("max-height: calc(2 * var(--reason-line))"))
        .collect();
    assert!(!rules.is_empty(), "no rule shortens a reason to two lines");
    for rule in rules {
        let selector = rule.rsplit('{').nth(1).unwrap_or(rule);
        assert!(
            selector.contains(":not(.reason-box-grown, .reason-ghost)"),
            "the waiting box is shortened too: {selector}"
        );
    }
}
