//! An entrance plays once, when its block arrives, and never again while the page lives. A swipe
//! screen's body and card column ease in on mount; a rule that drops or switches their fill while
//! a card is held, flying or exiting makes the finished entrance start over once the card is gone,
//! so the whole screen eased in again about half a second after every swipe (QW283). The sheets
//! hold the fill steady (`backwards`, never a held end state) and no `:has()` rule touches an
//! entrance's animation.

const SHEETS: [(&str, &str); 6] = [
    ("deck_page.css", include_str!("../assets/deck_page.css")),
    ("magic.css", include_str!("../assets/magic.css")),
    (
        "screens/components.css",
        include_str!("../assets/screens/components.css"),
    ),
    (
        "screens/screens-a.css",
        include_str!("../assets/screens/screens-a.css"),
    ),
    (
        "screens/screens-b.css",
        include_str!("../assets/screens/screens-b.css"),
    ),
    ("filter.css", include_str!("../assets/filter.css")),
];

/// Selector subjects that play an entrance on mount.
const ENTRANCES: [&str; 7] = [
    "content-enter",
    "chip-in",
    "row-enter",
    "web-swipe-select-body",
    "web-cards-swipe",
    "web-examples-body",
    "web-swipe-select-card",
];

/// Every `(selector, body)` pair of a sheet, nested rules included.
fn rules(css: &str) -> Vec<(String, String)> {
    let mut plain = String::new();
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        plain.push_str(&rest[..start]);
        rest = rest[start..]
            .split_once("*/")
            .map_or("", |(_, after)| after);
    }
    plain.push_str(rest);
    let css = plain.as_str();
    let mut out = Vec::new();
    let mut stack: Vec<(String, String)> = Vec::new();
    let mut prelude = String::new();
    for ch in css.chars() {
        match ch {
            '{' => {
                stack.push((prelude.trim().to_string(), String::new()));
                prelude.clear();
            }
            '}' => {
                if let Some(done) = stack.pop() {
                    out.push(done);
                }
                prelude.clear();
            }
            _ => {
                if let Some(top) = stack.last_mut() {
                    top.1.push(ch);
                }
                prelude.push(ch);
            }
        }
    }
    out
}

#[test]
fn no_has_rule_changes_an_entrance_animation() {
    for (name, css) in SHEETS {
        for (selector, body) in rules(css) {
            let touches_entrance = ENTRANCES.iter().any(|e| selector.contains(e));
            let sets_animation =
                body.contains("animation:") || body.contains("animation-fill-mode");
            assert!(
                !(selector.contains(":has(") && touches_entrance && sets_animation),
                "{name}: `{selector}` drops or flips an entrance's animation while something inside moves; the entrance replays when it stops"
            );
        }
    }
}

#[test]
fn entrances_never_hold_their_end_state() {
    for (name, css) in SHEETS {
        for (selector, body) in rules(css) {
            if !ENTRANCES.iter().any(|e| selector.contains(e)) {
                continue;
            }
            for line in body.lines().map(str::trim) {
                if line.starts_with("animation: content-enter") {
                    assert!(
                        line.ends_with("backwards;"),
                        "{name}: `{selector}` holds an entrance's end state: {line}"
                    );
                }
            }
        }
    }
    let screens_b = SHEETS
        .iter()
        .find(|(name, _)| *name == "screens/screens-b.css")
        .expect("screens-b.css is listed")
        .1;
    assert!(
        rules(screens_b).iter().any(|(selector, body)| {
            selector.starts_with(":is(.content-enter, .content-enter-delayed, .chip-in")
                && !selector.contains(":has(")
                && body.contains("animation-fill-mode: backwards")
        }),
        "the entrance classes keep one steady `backwards` fill"
    );
}
