//! A card row answers a click wherever it lights up. The hover fill is the whole `.card-row`'s,
//! while the click is its line's (`.card-row-compact`), so the line reaches over the row's padding
//! to its edge: its margin takes back exactly what the row pads, and its own padding puts it
//! again, which leaves the contents where the row's padding would.

const MAGIC: &str = include_str!("../assets/magic.css");

/// The value of `property` in the first rule for exactly `selector`.
fn value<'a>(selector: &str, property: &str) -> Option<&'a str> {
    let start = MAGIC.find(&format!("\n{selector} {{"))?;
    let body = MAGIC.get(start..)?.split("\n}").next()?;
    body.lines()
        .find_map(|line| line.trim().strip_prefix(property)?.strip_prefix(": "))
        .map(|value| value.trim_end_matches(';'))
}

#[test]
fn the_line_that_takes_the_click_reaches_the_rows_edge() {
    let row = value(".card-row", "padding").unwrap();
    let (block, inline) = row.split_once(' ').unwrap();
    assert_eq!(
        value(".card-row-compact", "margin"),
        Some(format!("calc(-1 * {block}) calc(-1 * {inline})").as_str()),
        "the line's margin takes back the row's padding"
    );
    assert_eq!(
        value(".card-row-compact", "padding"),
        Some(row),
        "the line pads its contents as the row does"
    );
}

#[test]
fn the_caret_stays_clear_of_the_rows_edge() {
    let row = value(".card-row", "padding").unwrap();
    let (_, inline) = row.split_once(' ').unwrap();
    assert_eq!(
        value(".card-row-compact .card-row-arrow", "right"),
        Some(inline),
        "the caret keeps the row's inset"
    );
    assert_eq!(
        value(".card-row-compact", "padding-right"),
        Some(format!("calc({inline} + 1.375rem + var(--space-2))").as_str()),
        "the name stops short of the caret"
    );
}
