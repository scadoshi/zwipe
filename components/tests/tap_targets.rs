//! A phone's card actions stand a chip tall, 8px apart on a line as a wide window's do and 16px
//! apart between lines, each reaching half of each gap past its edges, so neighboring reaches
//! meet at the gap's middle without overlapping and a tap box is at least 40px tall.

const MAGIC: &str = include_str!("../assets/magic.css");

/// The body of the first rule in `css` from `selector`, after `from`.
fn rule<'css>(css: &'css str, from: usize, selector: &str) -> Option<&'css str> {
    let at = css.get(from..)?.find(selector)?.checked_add(from)?;
    css.get(at..)?.split('}').next()
}

/// A length in px from `2rem`, `1px`, `var(--space-1)` or `calc(-1 * var(--space-1) - 1px)`'s
/// terms, at a 16px rem with `--space-1` at 0.25rem and `--space-2` at 0.5rem; the sign is
/// dropped.
fn px(length: &str) -> Option<f64> {
    length
        .strip_prefix("calc(")
        .and_then(|inner| inner.strip_suffix(')'))
        .unwrap_or(length)
        .split(" - ")
        .map(|term| {
            let term = term
                .trim()
                .trim_start_matches("-1 * ")
                .trim_start_matches('-');
            match term {
                "var(--space-1)" => return Some(4.0),
                "var(--space-2)" => return Some(8.0),
                "var(--space-4)" => return Some(16.0),
                _ => {}
            }
            match term.strip_suffix("rem") {
                Some(rem) => rem.parse::<f64>().ok().map(|rem| rem * 16.0),
                None => term.strip_suffix("px")?.parse::<f64>().ok(),
            }
        })
        .sum()
}

/// The value of `property` in a rule body.
fn value<'css>(body: &'css str, property: &str) -> Option<&'css str> {
    let (_, rest) = body.split_once(&format!("{property}: "))?;
    rest.split(';').next()
}

/// The kit's `--chip-h`, 1.625rem, in px.
const CHIP_H: f64 = 26.0;

#[test]
fn a_phone_s_card_action_reaches_half_of_each_gap_past_its_border() {
    // An absolute reach is placed from the padding box, inside the border.
    let media = MAGIC
        .find("@media (max-width: 899px) {\n    /* A card's actions on a phone")
        .expect("the phone block");
    let base = rule(MAGIC, 0, ".card-action-btn {").expect("the button's own rule");
    let border = value(base, "border")
        .and_then(|border| px(border.split(' ').next()?))
        .expect("the border's width");
    let chips = rule(MAGIC, 0, ":is(.detail-chip, ").expect("the chips' shared rule");
    assert!(chips.contains(".card-action-btn"), "{chips}");
    assert_eq!(value(chips, "min-height"), Some("var(--chip-h)"), "{chips}");
    let button = rule(MAGIC, media, ".card-action-btn {").expect("the button rule");
    assert!(!button.contains("height"), "a chip tall on a phone too: {button}");
    let reach = rule(MAGIC, media, ".card-action-btn::before {").expect("the reach rule");
    let (up, across) = value(reach, "inset")
        .and_then(|inset| inset.split_once(") calc("))
        .and_then(|(up, across)| {
            Some((px(&format!("{up})"))?, px(&format!("calc({across}"))?))
        })
        .expect("the reach, up and down then across");
    let row = rule(MAGIC, media, ".card-action-row {").expect("the row rule");
    let (lines, buttons) = value(row, "gap")
        .and_then(|gap| gap.split_once(' '))
        .and_then(|(lines, buttons)| Some((px(lines)?, px(buttons)?)))
        .expect("the gaps, between lines then between buttons");
    assert!(
        (2.0 * (across - border) - buttons).abs() < 0.01,
        "{across}px across, {buttons}px between buttons"
    );
    assert!(
        (2.0 * (up - border) - lines).abs() < 0.01,
        "{up}px up and down, {lines}px between lines"
    );
    let reached = CHIP_H - 2.0 * border + 2.0 * up;
    assert!(
        reached >= 40.0,
        "{CHIP_H}px tall, {border}px border, {up}px reach: {reached}px"
    );
}
