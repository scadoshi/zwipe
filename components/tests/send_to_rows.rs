//! In the Send to popup the head (its label chip and boards), the filter row and the deck list are
//! one block: one spacing token between them and no rule across it.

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
fn the_head_the_filter_and_the_decks_are_one_block() {
    let body = rule(SCREENS, ".send-to-body").unwrap_or_default();
    assert_eq!(
        value(body, "gap"),
        Some("var(--space-2)"),
        "one gap: {body}"
    );
    for selector in [".send-to-head", ".send-to-filter", ".send-to-list"] {
        let declarations = rule(SCREENS, selector).unwrap_or_default();
        let padding = value(declarations, "padding").unwrap_or_default();
        assert!(
            matches!(bottom(padding), Some("0" | "var(--space-1)")),
            "{selector} leaves the spacing to the gap: {declarations}"
        );
        assert!(
            value(declarations, "border-top").is_none(),
            "no rule across the block at {selector}"
        );
    }
}

#[test]
fn the_decks_wrap_to_the_right_edge() {
    let list = SCREENS
        .split_once(".send-to-list,\n.send-to-ghosts {")
        .and_then(|(_, rest)| rest.split_once('}'))
        .map_or("", |(body, _)| body);
    assert_eq!(value(list, "flex-wrap"), Some("wrap"), "{list}");
    assert_eq!(value(list, "justify-content"), Some("flex-end"), "{list}");
}
