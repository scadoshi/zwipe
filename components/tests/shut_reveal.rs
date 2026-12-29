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
