//! Every dock button is a raised button with the top highlight, as every other pressable button
//! is: the kit's control shadow, its light top edge included, on every dock of the web app, the
//! phone app and zwipe.net. A dock floating over a page adds the float shadow under it; a sheet's
//! dock, where the sheet floats, casts the control shadow alone. No sheet zwipe ships takes that
//! raise off a dock button at rest, and no screen puts a button in a dock that is not one.

#![expect(
    clippy::string_slice,
    clippy::arithmetic_side_effects,
    clippy::expect_used,
    clippy::panic,
    reason = "a test: a bad slice or a missing rule fails it"
)]

use std::fs;
use std::path::{Path, PathBuf};

const MAGIC: &str = include_str!("../assets/magic.css");

/// The sheets zwipe owns that style its docks, by path for the failure message.
const SHEETS: [(&str, &str); 10] = [
    ("components/assets/magic.css", MAGIC),
    (
        "components/assets/deck_page.css",
        include_str!("../assets/deck_page.css"),
    ),
    (
        "components/assets/filter.css",
        include_str!("../assets/filter.css"),
    ),
    (
        "components/assets/screens/base.css",
        include_str!("../assets/screens/base.css"),
    ),
    (
        "components/assets/screens/components.css",
        include_str!("../assets/screens/components.css"),
    ),
    (
        "components/assets/screens/screens-a.css",
        include_str!("../assets/screens/screens-a.css"),
    ),
    (
        "components/assets/screens/screens-b.css",
        include_str!("../assets/screens/screens-b.css"),
    ),
    (
        "zwiper-web/assets/web.css",
        include_str!("../../zwiper-web/assets/web.css"),
    ),
    (
        "zwiper/assets/main.css",
        include_str!("../../zwiper/assets/main.css"),
    ),
    (
        "zite/assets/style.css",
        include_str!("../../zite/assets/style.css"),
    ),
];

/// The crates whose screens draw docks.
const SOURCES: [&str; 5] = [
    "components/src",
    "zwiper-web/src",
    "zwiper/src",
    "zwipe-ui/src",
    "zite/src",
];

/// The body of the rule `selector {` in `sheet`, up to its closing brace.
fn rule<'a>(sheet: &'a str, selector: &str) -> &'a str {
    let head = format!("{selector} {{");
    let at = sheet
        .find(&head)
        .unwrap_or_else(|| panic!("magic.css lost the rule {selector}"));
    let body = &sheet[at + head.len()..];
    &body[..body.find('}').expect("a closed rule")]
}

#[test]
fn a_dock_button_casts_the_control_shadow() {
    let floating = rule(
        MAGIC,
        ".action-dock-btn:where(button, a, [role=\"button\"])",
    );
    assert!(
        floating.contains("box-shadow: var(--shadow-control), var(--shadow-md);"),
        "a floating dock's button casts the control shadow (top highlight included) over the float shadow"
    );
    let in_sheet = rule(
        MAGIC,
        ".sheet-dock .action-dock-btn:where(button, a, [role=\"button\"])",
    );
    assert!(
        in_sheet.contains("box-shadow: var(--shadow-control);"),
        "a sheet dock's button casts the control shadow, top highlight included"
    );
}

/// Each rule in `sheet` as its selector and body, nested blocks flattened.
fn rules(sheet: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = sheet;
    while let Some(open) = rest.find('{') {
        let selector = rest[..open]
            .rsplit(['}', ';'])
            .next()
            .unwrap_or("")
            .rsplit("*/")
            .next()
            .unwrap_or("")
            .trim()
            .to_owned();
        let after = &rest[open + 1..];
        let (Some(close), nested) = (after.find('}'), after.find('{')) else {
            break;
        };
        if nested.is_some_and(|n| n < close) {
            // An at-rule: step inside it and read its rules.
            rest = after;
            continue;
        }
        out.push((selector, after[..close].to_owned()));
        rest = &after[close + 1..];
    }
    out
}

/// A selector that styles a dock's button at rest: not pressed and not a skeleton's ghost.
fn styles_a_resting_dock_button(selector: &str) -> bool {
    let dock = [
        ".action-dock-btn",
        ".swipe-dock-btn",
        ".action-dock >",
        ".dock-word",
    ];
    selector.split(',').any(|one| {
        dock.iter().any(|d| one.contains(d))
            && !one.contains(":active")
            && !one.contains("ghost")
            && !one.contains("::")
    })
}

#[test]
fn no_sheet_flattens_a_dock_button() {
    let mut bad = Vec::new();
    for (path, sheet) in SHEETS {
        for (selector, body) in rules(sheet) {
            if !styles_a_resting_dock_button(&selector) {
                continue;
            }
            for decl in body.split(';') {
                let Some((prop, value)) = decl.trim().split_once(':') else {
                    continue;
                };
                let value = value.trim();
                let flat = match prop.trim() {
                    "box-shadow" => !value.starts_with("var(--shadow-control"),
                    "background" | "background-color" => value == "transparent" || value == "none",
                    _ => false,
                };
                if flat {
                    bad.push(format!("{path}: {selector} {{ {}: {value} }}", prop.trim()));
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "a dock button stays a raised button: the control shadow and its fill. These take it off:\n{}",
        bad.join("\n")
    );
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("a source dir").flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Whether `line` opens a dock: a class whose first name is `action-dock` itself.
fn opens_a_dock(line: &str) -> bool {
    line.split('"').skip(1).step_by(2).any(|class| {
        class
            .split_whitespace()
            .next()
            .is_some_and(|first| first == "action-dock")
    })
}

#[test]
fn every_button_in_a_dock_is_a_dock_button() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for dir in SOURCES {
        rust_files(&root.join(dir), &mut files);
    }
    let mut bad = Vec::new();
    for file in files {
        let source = fs::read_to_string(&file).expect("a readable source");
        let lines: Vec<&str> = source.lines().collect();
        for (at, line) in lines.iter().enumerate() {
            if !line.contains("class:") || !opens_a_dock(line) {
                continue;
            }
            // The dock's element opened on this line or the one above it; walk its block.
            let start = if line.trim_start().starts_with("class:") {
                at.saturating_sub(1)
            } else {
                at
            };
            let mut depth = 0_i32;
            for (i, inner) in lines.iter().enumerate().skip(start) {
                depth += i32::try_from(inner.matches('{').count()).unwrap_or(0);
                depth -= i32::try_from(inner.matches('}').count()).unwrap_or(0);
                let trimmed = inner.trim_start();
                let button = trimmed.starts_with("button {") || trimmed.starts_with("Button {");
                if button && i > at {
                    // Its class is among the attributes that follow it.
                    let class = lines
                        .iter()
                        .skip(i + 1)
                        .take(4)
                        .find(|l| l.trim_start().starts_with("class:"))
                        .copied()
                        .unwrap_or("");
                    if !class.contains("action-dock-btn") {
                        bad.push(format!(
                            "{}:{}",
                            file.strip_prefix(&root).unwrap_or(&file).display(),
                            i + 1
                        ));
                    }
                }
                if depth <= 0 && i > start {
                    break;
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "every button in a dock is the shared dock button (class action-dock-btn):\n{}",
        bad.join("\n")
    );
}
