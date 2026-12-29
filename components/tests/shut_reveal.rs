//! A shut tag, keyword or deck list reveal has no height at all: the room its open content keeps
//! for shadows is there only while it is open, so nothing hangs past what holds it.

/// The app's stylesheet.
const MAGIC_CSS: &str = include_str!("../assets/magic.css");

/// The rule that opens with `selector`, without its braces.
fn rule(selector: &str) -> &'static str {
    MAGIC_CSS
        .split_once(&format!("\n{selector} {{"))
        .and_then(|(_, rest)| rest.split_once('}'))
        .map_or("", |(body, _)| body)
}

#[test]
fn a_reveal_keeps_room_under_it_only_while_open() {
    let shut = rule(".keyword-reveal-inner");
    assert!(
        shut.contains("padding: 0 var(--reveal-shadow-room);"),
        "{shut}"
    );
    assert!(
        shut.contains("margin: 0 calc(-1 * var(--reveal-shadow-room));"),
        "{shut}"
    );
    let open = rule(".keyword-reveal.open > .keyword-reveal-inner");
    assert!(
        open.contains("padding-bottom: var(--reveal-shadow-room);"),
        "{open}"
    );
    assert!(
        open.contains("margin-bottom: calc(-1 * var(--reveal-shadow-room));"),
        "{open}"
    );
}

/// A role's button starts right under the shut tag list of the row above, so any height the shut
/// list kept would lie over the button's top and take its presses, on the web and in the app.
#[test]
fn no_rule_gives_a_shut_reveal_a_height_over_the_button_under_it() {
    const WEB_CSS: &str = include_str!("../../zwiper-web/assets/sheets/05-magic.css");
    for (sheet, css) in [("the app's", MAGIC_CSS), ("the web's", WEB_CSS)] {
        let mut shut_rules = 0;
        for block in css.split('}') {
            let Some((selector, body)) = block.rsplit_once('{') else {
                continue;
            };
            let selector = selector.rsplit("*/").next().unwrap_or(selector).trim();
            if !selector.contains(".keyword-reveal-inner") || selector.contains(".open") {
                continue;
            }
            shut_rules += 1;
            for line in body.lines().map(str::trim) {
                for tall in ["padding-top", "padding-bottom", "margin-bottom", "height"] {
                    assert!(
                        !line.starts_with(&format!("{tall}:")),
                        "{sheet} {selector}: {line}"
                    );
                }
                if let Some(padding) = line.strip_prefix("padding:") {
                    assert!(
                        padding.trim().starts_with("0 "),
                        "{sheet} {selector}: {line}"
                    );
                }
            }
        }
        assert!(shut_rules > 0, "{sheet} sheet has the rule");
    }
}
