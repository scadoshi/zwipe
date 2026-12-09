//! zwipe's own sheets draw no visible border on a filled button or chip, nor on a nav or footer
//! link, which are plain text. The kit fills buttons and chips, and on iOS the squircle mask cuts
//! a border at every corner, so an outline a zwipe rule adds shows as broken lines on a phone. A field's clear × keeps its red outline and goes unmasked instead
//! (`filter.css`).

#![expect(
    clippy::string_slice,
    clippy::arithmetic_side_effects,
    reason = "a test: slices sheet text at the byte offsets it scanned"
)]

use std::fs;
use std::path::Path;

/// zwipe's sheets, from the workspace root.
const SHEETS: &[&str] = &[
    "components/assets/card_lift.css",
    "components/assets/deck_page.css",
    "components/assets/filter.css",
    "components/assets/guides.css",
    "components/assets/magic.css",
    "components/assets/screens/base.css",
    "components/assets/screens/components.css",
    "components/assets/screens/screens-a.css",
    "components/assets/screens/screens-b.css",
    "zwiper-web/assets/web.css",
    "zwiper/assets/main.css",
];

/// The filled controls, the kit's buttons and chips and zwipe's own, by class.
const CONTROLS: &[&str] = &[
    "btn",
    "btn-xs",
    "btn-action",
    "btn-primary",
    "btn-danger",
    "btn-action-danger",
    "chip",
    "chip-xs",
    "chip-unselected",
    "stepper-btn",
    "nav-icon",
    "sheet-close",
    "card-action-btn",
    "card-flip-button",
    "otag-examples-btn",
    "set-chip",
    "app-nav-support",
    "app-nav-logout",
];

/// The lists of plain text links: a rule may not outline a link or button inside one.
const LINK_LISTS: &[&str] = &["nav-links", "footer-links", "site-footer-row", "menu-rows"];

/// `css` without its comments.
fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        rest = rest[start..]
            .find("*/")
            .map_or("", |end| &rest[start + end + 2..]);
    }
    out.push_str(rest);
    out
}

/// Every style rule in `css` as its selector and its declarations, at any depth of `@media`,
/// `@container` or `@supports`.
fn rules(css: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut rest = css;
    while let Some(open) = rest.find('{') {
        let head = rest[..open].trim();
        let after = &rest[open + 1..];
        if head.starts_with('@') {
            // A group rule: descend into it.
            rest = after;
            continue;
        }
        let close = after.find('}').unwrap_or(after.len());
        found.push((head.to_owned(), after[..close].to_owned()));
        // Skip the rule's own closing brace and any group closes after it.
        rest = after.get(close + 1..).unwrap_or("");
        rest = rest.trim_start_matches(|c: char| c == '}' || c.is_whitespace());
    }
    found
}

/// `selector` with every parenthesized argument (`:not(..)`, `:has(..)`) dropped.
fn without_arguments(selector: &str) -> String {
    let mut depth = 0_u32;
    selector
        .chars()
        .filter(|&c| {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth = depth.saturating_sub(1);
                    return false;
                }
                _ => {}
            }
            depth == 0
        })
        .collect()
}

/// Whether one selector of a list styles a kit control itself: its last compound, past every
/// combinator, names a control class (an `:is(..)` list counts), and it styles no pseudo
/// element.
fn targets_control(selector: &str) -> bool {
    if selector.contains("::") {
        return false;
    }
    let is_list = selector
        .rsplit([' ', '>', '+', '~'])
        .next()
        .unwrap_or("")
        .starts_with(":is(");
    let subject = if is_list {
        selector.rsplit(":is(").next().unwrap_or("").to_owned()
    } else {
        let bare = without_arguments(selector);
        bare.rsplit([' ', '>', '+', '~'])
            .next()
            .unwrap_or("")
            .to_owned()
    };
    subject.split('.').skip(1).any(|class| {
        let name: String = class
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        CONTROLS.contains(&name.as_str())
    })
}

/// Whether one selector styles a link or button inside one of the [`LINK_LISTS`].
fn targets_plain_link(selector: &str) -> bool {
    let bare = without_arguments(selector);
    let subject = bare.rsplit([' ', '>', '+', '~']).next().unwrap_or("");
    let element: String = subject
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect();
    matches!(element.as_str(), "a" | "button")
        && LINK_LISTS
            .iter()
            .any(|list| bare.contains(&format!(".{list} ")) || bare.contains(&format!(".{list}>")))
}

/// The visible border declarations in `body`: a border, its width or its color, on any side,
/// unless none, zero or transparent.
fn visible_borders(body: &str) -> Vec<String> {
    body.split(';')
        .filter_map(|declaration| {
            let (property, value) = declaration.split_once(':')?;
            let property = property.trim();
            let value = value.trim();
            let border = property.starts_with("border")
                && !property.contains("radius")
                && !property.contains("collapse")
                && !property.contains("spacing")
                && !property.contains("style")
                && !property.contains("image");
            let hidden = value == "none"
                || value == "0"
                || value.starts_with("0 ")
                || value.contains("transparent")
                || value.starts_with("0px")
                || value == "inherit";
            (border && !hidden).then(|| format!("{property}: {value}"))
        })
        .collect()
}

#[test]
fn no_zwipe_rule_outlines_a_kit_button_a_chip_or_a_nav_link() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut outlined = Vec::new();
    for sheet in SHEETS {
        let css = fs::read_to_string(root.join(sheet)).unwrap();
        for (selector, body) in rules(&strip_comments(&css)) {
            let borders = visible_borders(&body);
            if borders.is_empty() {
                continue;
            }
            for one in selector.split(',').map(str::trim) {
                if targets_control(one) || targets_plain_link(one) {
                    outlined.push(format!("{sheet}: {one} {{ {} }}", borders.join("; ")));
                }
            }
        }
    }
    assert!(
        outlined.is_empty(),
        "kit buttons and chips are filled and nav and footer links are plain text, with no border:\n{}",
        outlined.join("\n")
    );
}

#[test]
fn the_check_sees_an_outlined_control_and_passes_a_plain_one() {
    let css = "@media (hover: hover) {\n  .row > .btn:hover { border: 1px solid red; }\n}\n\
               .panel:not(.btn) { border: 1px solid red; }\n\
               .chip-xs { border: 1px solid transparent; }\n\
               .btn::after { border: 2px solid red; }\n\
               .x :is(.chip, .nav-icon) { border-color: red; }\n\
               .footer-links > a:hover { border: 1px solid red; }\n\
               .web-app-nav .nav-links > li > a { border-bottom: 2px solid red; }\n\
               .footer-links > a { color: red; }\n";
    let outlined: Vec<String> = rules(css)
        .into_iter()
        .filter(|(selector, body)| {
            !visible_borders(body).is_empty()
                && selector
                    .split(',')
                    .any(|s| targets_control(s.trim()) || targets_plain_link(s.trim()))
        })
        .map(|(selector, _)| selector)
        .collect();
    assert_eq!(
        outlined,
        [
            ".row > .btn:hover",
            ".x :is(.chip, .nav-icon)",
            ".footer-links > a:hover",
            ".web-app-nav .nav-links > li > a",
        ]
    );
}
