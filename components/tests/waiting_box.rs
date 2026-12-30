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

/// The waiting box and the reason stand in the same place over the card: a line more in one than
/// in the other moves the card when the reason comes.
#[test]
fn a_phone_drops_a_gray_line_for_the_status_and_one_more_when_short() {
    let blocks: Vec<&str> = SCREENS.split("\n@media ").collect();
    let hides = |media: &str, line: &str| {
        blocks
            .iter()
            .filter(|block| block.starts_with(media))
            .flat_map(|block| block.split("\n}").next().unwrap_or(block).split('}'))
            .any(|rule| rule.contains(line) && rule.contains("display: none"))
    };
    let phone = "(max-width: 899.98px) {";
    let short = "(max-width: 899.98px) and (max-height: 740px) {";
    let with_status = ".cuts-top .reason-status:not(:empty) ~ .reason-ghost-line";
    assert!(
        hides(phone, &format!("{with_status}:nth-of-type(3)")),
        "the status and three gray lines stand taller than a three-line reason"
    );
    assert!(
        hides(short, ".cuts-top .reason-ghost-line:nth-of-type(3)"),
        "three gray lines stand taller than a two-line reason"
    );
    assert!(
        hides(short, &format!("{with_status}:nth-of-type(2)")),
        "the status and two gray lines stand taller than a two-line reason"
    );
}

/// Wide, a reason has up to three lines: the status stands for one of the waiting box's three,
/// and with no status all three gray lines stay.
#[test]
fn a_wide_window_drops_one_gray_line_for_the_status_and_none_without_it() {
    let hidden: Vec<&str> = SCREENS
        .split("\n@media ")
        .filter(|block| block.starts_with("(min-width: 900px) {"))
        .flat_map(|block| block.split("\n}").next().unwrap_or(block).split('}'))
        .filter(|rule| rule.contains(".reason-ghost-line") && rule.contains("display: none"))
        .filter_map(|rule| rule.rsplit('{').nth(1))
        .map(str::trim)
        .collect();
    assert_eq!(
        hidden,
        [".cuts-top .reason-status:not(:empty) ~ .reason-ghost-line:nth-of-type(3)"]
    );
}
