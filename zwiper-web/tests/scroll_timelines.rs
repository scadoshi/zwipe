//! An entrance runs by the clock. `animation-name` alone swaps the keyframes of whatever animation
//! the element already has and keeps its timeline, so on an element that animates by scrolling the
//! entrance sits wherever the scroll is: a card page's panels stood at 11% opacity (QW432). A rule
//! for such an element writes the `animation` shorthand, which sets the timeline back to the clock,
//! or names its timelines itself.

use std::collections::HashSet;

/// Every sheet that draws or places a scroll-driven element.
const SHEETS: [(&str, &str); 7] = [
    ("web.css", include_str!("../assets/web.css")),
    (
        "03-components.css",
        include_str!("../assets/sheets/03-components.css"),
    ),
    (
        "05-magic.css",
        include_str!("../assets/sheets/05-magic.css"),
    ),
    (
        "07-screens.css",
        include_str!("../assets/sheets/07-screens.css"),
    ),
    (
        "10-deck-page.css",
        include_str!("../assets/sheets/10-deck-page.css"),
    ),
    ("main.css", include_str!("../../zwiper/assets/main.css")),
    (
        "zite's style.css",
        include_str!("../../zite/assets/style.css"),
    ),
];

/// Every innermost `(selector, declarations)` pair of a sheet, comments left out.
fn rules(css: &str) -> Vec<(String, String)> {
    let plain: String = css
        .split("/*")
        .enumerate()
        .map(|(at, part)| match at {
            0 => part,
            _ => part.split_once("*/").map_or("", |(_, after)| after),
        })
        .collect();
    plain
        .split('}')
        .filter_map(|part| {
            let (head, declarations) = part.rsplit_once('{')?;
            let selector = head.rsplit(['{', ';']).next()?;
            Some((selector.trim().to_owned(), declarations.to_owned()))
        })
        .collect()
}

/// The classes a selector's own element may carry, across its list: those of each last compound,
/// `:is()` lists included and `:not()` and `:has()` ones left out.
fn subject_classes(selector: &str) -> HashSet<String> {
    let mut found = HashSet::new();
    let mut last = String::new();
    // For each open bracket, whether what it holds describes the element itself.
    let mut open: Vec<bool> = Vec::new();
    for c in selector.chars().chain([',']) {
        match c {
            '(' => open.push(!last.ends_with(":not") && !last.ends_with(":has")),
            ')' => {
                open.pop();
                last.push(' ');
            }
            ',' if open.is_empty() => found.extend(classes(&std::mem::take(&mut last))),
            ' ' | '\n' | '>' | '+' | '~' if open.is_empty() => {
                if !last.trim().is_empty() && c != ' ' && c != '\n' {
                    last.clear();
                } else if !last.is_empty() {
                    last.push('\n');
                }
            }
            _ if open.iter().all(|own| *own) => {
                if open.is_empty() && last.ends_with('\n') {
                    last.clear();
                }
                last.push(c);
            }
            _ => {}
        }
    }
    found
}

/// The class names in a compound selector.
fn classes(compound: &str) -> Vec<String> {
    compound
        .split('.')
        .skip(1)
        .map(|part| {
            part.chars()
                .take_while(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
                .collect()
        })
        .collect()
}

#[test]
fn no_entrance_lands_on_a_scroll_timeline() {
    let all: Vec<(&str, String, String)> = SHEETS
        .into_iter()
        .flat_map(|(name, css)| rules(css).into_iter().map(move |(s, d)| (name, s, d)))
        .collect();
    let scrolled: HashSet<String> = all
        .iter()
        .filter(|(_, _, declarations)| {
            declarations.contains("animation-timeline:")
                && !declarations.contains("animation-timeline: auto")
        })
        .flat_map(|(_, selector, _)| subject_classes(selector))
        .collect();
    for known in ["web-card-stats", "web-swipe-details", "swipe-panel-scroll"] {
        assert!(scrolled.contains(known), "{known} animates by scrolling");
    }
    for (sheet, selector, declarations) in &all {
        let renames = declarations.contains("animation-name:")
            && !declarations.contains("animation:")
            && !declarations.contains("animation-timeline:");
        let shared: Vec<String> = subject_classes(selector)
            .intersection(&scrolled)
            .cloned()
            .collect();
        assert!(
            !renames || shared.is_empty(),
            "{sheet}: `{selector}` names new keyframes for {shared:?}, which animates by scrolling, \
             so they run on its scroll; write the `animation` shorthand"
        );
    }
}

#[test]
fn a_selector_s_own_classes_are_its_last_compound_s() {
    let own = |selector: &str| {
        let mut found: Vec<String> = subject_classes(selector).into_iter().collect();
        found.sort();
        found
    };
    assert_eq!(own(".a .b > .c.d"), ["c", "d"]);
    assert_eq!(own(".a > :is(.b, .c).d"), ["b", "c", "d"]);
    assert_eq!(own(".a :is(.b, .c > .d)::after"), ["b", "c", "d"]);
    assert_eq!(own(".a:not(.b), .c:has(> .d)"), ["a", "c"]);
    assert_eq!(own(".a:not(:is(.b, .c) *)"), ["a"]);
}

#[test]
fn a_docked_panel_shrinks_to_none_and_never_below() {
    let css = include_str!("../assets/web.css");
    let shrink = css
        .split_once("@keyframes web-dock-panel-rise {")
        .and_then(|(_, rest)| rest.split_once("\n}"))
        .map_or("", |(frames, _)| frames);
    assert!(shrink.contains("max-height: var(--web-dock-panel-room);"));
    assert!(
        shrink.contains("max-height: 0;"),
        "a height below zero reads as zero before it eases, so the panel lags the footer: {shrink}"
    );
}
