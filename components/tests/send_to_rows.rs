//! In the Send to popup the head (its label chip and boards) sits as far above the filter row as
//! the filter row sits above the deck list: one spacing token for both gaps.

const SCREENS: &str = include_str!("../assets/screens/screens-b.css");

/// The declarations of the first rule whose selector is exactly `selector`, if there is one.
fn rule<'css>(css: &'css str, selector: &str) -> Option<&'css str> {
    let (_, rest) = css.split_once(&format!("\n{selector} {{"))?;
    let (body, _) = rest.split_once('}')?;
    Some(body)
}

/// The value `property` takes in `declarations`, if it is declared there.
fn value<'css>(declarations: &'css str, property: &str) -> Option<&'css str> {
    let prefix = format!("{property}:");
    declarations
        .lines()
        .find_map(|line| line.trim().strip_prefix(prefix.as_str()))
        .map(|v| v.trim().trim_end_matches(';'))
}

/// The bottom of a `padding` shorthand: its third value, or its first when it has one value.
fn bottom(padding: &str) -> Option<&str> {
    let parts: Vec<&str> = padding.split_whitespace().collect();
    match parts.as_slice() {
        [all] => Some(all),
        [vertical, _] => Some(vertical),
        [_, _, bottom] | [_, _, bottom, _] => Some(bottom),
        _ => None,
    }
}

#[test]
fn the_head_clears_the_filter_by_the_gap_the_filter_clears_the_list() {
    let head = rule(SCREENS, ".send-to-head").unwrap_or_default();
    let filter = rule(SCREENS, ".send-to-filter").unwrap_or_default();
    let below_head = value(head, "padding").and_then(bottom);
    assert_eq!(
        below_head,
        Some("var(--space-2)"),
        "the head's gap below it: {head}"
    );
    assert_eq!(
        value(filter, "padding").and_then(bottom),
        below_head,
        "the filter's gap below it: {filter}"
    );
}
