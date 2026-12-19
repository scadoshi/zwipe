//! Every label in the web, the app and zwipe.net's source wears one of the row label classes
//! (`chip-row-label`, `label-xs`, `settings-row-label`), which take the one label style
//! `row_label.rs` holds: a `label` element in rsx names one of them, and a class named `*-label`
//! is either one of them or listed in `NOT_ROW_LABELS` with what it marks instead. A label that
//! takes a class of its own fails here, so it can't drift from the shared size, weight and color.

use std::fs;
use std::path::{Path, PathBuf};

/// The classes that label a row.
const LABELS: [&str; 3] = ["chip-row-label", "label-xs", "settings-row-label"];

/// Source roots the check reads, from the workspace root.
const ROOTS: [&str; 4] = ["components/src", "zwiper-web/src", "zwiper/src", "zite/src"];

/// Classes named `*-label` that mark something other than a control's label: (class, what).
const NOT_ROW_LABELS: [(&str, &str); 16] = [
    ("activity-ghost-label", "a skeleton bar"),
    ("card-details-ghost-label", "a skeleton bar"),
    ("card-group-label", "a deck group's heading over its cards"),
    (
        "card-search-label",
        "the search glass, an icon with no words",
    ),
    ("chart-chip-label", "a chart bar's own words"),
    ("chart-label", "a chart bar's own words"),
    ("chart-row-label", "a chart bar's own words"),
    ("data-table-ghost-label", "a skeleton bar"),
    ("deck-featured-label", "the featured card's caption"),
    ("featured-label", "the featured card's caption"),
    ("home-explore-label", "an Explore tile's caption"),
    ("home-hand-label", "a hand card's caption"),
    ("set-label", "a set chip's own words"),
    ("stat-label", "a count's caption under its number"),
    ("swipe-dock-label", "a dock button's words"),
    ("theme-group-label", "a theme list's group heading"),
];

/// rsx `label` elements that keep the form style, labels on top: (file, why).
const FORM_LABELS: [(&str, &str); 1] = [(
    "zite/src/pages/reset.rs",
    "the password reset form's fields, labeled on top like every sign-in form",
)];

/// Every `.rs` file under `dir`.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// The string literals that follow `class:` in `text`.
fn class_literals(text: &str) -> Vec<&str> {
    text.match_indices("class:")
        .filter_map(|(at, _)| {
            let rest = text.get(at.saturating_add(6)..)?.trim_start();
            let body = rest.strip_prefix('"')?;
            body.split('"').next()
        })
        .collect()
}

/// The class literal of each rsx `label` element in `text`, a line that opens with `label {`, or
/// "" for one with none.
fn label_elements(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().map(str::trim_start).collect();
    lines
        .iter()
        .enumerate()
        .filter_map(|(at, line)| {
            let rest = line.strip_prefix("label {")?;
            let rest = if rest.trim().is_empty() {
                lines.get(at.saturating_add(1)).copied().unwrap_or("")
            } else {
                rest.trim_start()
            };
            let class = rest
                .strip_prefix("class:")
                .and_then(|r| r.trim_start().strip_prefix('"'))
                .and_then(|r| r.split('"').next())
                .unwrap_or("");
            Some(class.to_owned())
        })
        .collect()
}

/// Every place in `files` that breaks the rule, as "file: what".
fn misses(files: &[(String, String)]) -> Vec<String> {
    let mut found = Vec::new();
    for (file, text) in files {
        for class in class_literals(text) {
            for token in class.split_whitespace() {
                let named = token.ends_with("-label") && !token.contains('{');
                if named
                    && !LABELS.contains(&token)
                    && !NOT_ROW_LABELS.iter().any(|&(c, _)| c == token)
                {
                    found.push(format!("{file}: class {token}"));
                }
            }
        }
        if FORM_LABELS.iter().any(|&(f, _)| f == file) {
            continue;
        }
        for class in label_elements(text) {
            let row = class.split_whitespace().any(|t| LABELS.contains(&t));
            let icon = class.contains("card-search-label");
            if !row && !icon {
                found.push(format!("{file}: label {{ class: \"{class}\" }}"));
            }
        }
    }
    found
}

/// The client crates' source, as (path from the workspace root, text).
fn workspace_sources() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    let mut paths = Vec::new();
    for dir in ROOTS {
        sources(&root.join(dir), &mut paths);
    }
    paths
        .into_iter()
        .filter_map(|path| {
            let text = fs::read_to_string(&path).ok()?;
            let name = path
                .strip_prefix(&root)
                .ok()?
                .to_string_lossy()
                .into_owned();
            Some((name, text))
        })
        .collect()
}

#[test]
fn every_label_wears_a_row_label_class() {
    let files = workspace_sources();
    assert!(
        files.len() > 100,
        "read only {} source files; the roots moved?",
        files.len()
    );
    let found = misses(&files);
    assert!(
        found.is_empty(),
        "a label takes chip-row-label, label-xs or settings-row-label, or its class is listed in \
         NOT_ROW_LABELS with what it marks:\n{}",
        found.join("\n")
    );
}

#[test]
fn every_listed_class_is_still_used() {
    let files = workspace_sources();
    for (class, what) in NOT_ROW_LABELS {
        let used = files.iter().any(|(_, text)| text.contains(class));
        assert!(
            used,
            "{class} ({what}) is no longer used; drop it from NOT_ROW_LABELS"
        );
    }
}

#[test]
fn the_check_catches_a_label_of_its_own() {
    let planted = [
        (
            "components/src/planted.rs".to_owned(),
            r#"rsx! { span { class: "deck-tags-label", "Tags" } }"#.to_owned(),
        ),
        (
            "components/src/planted_form.rs".to_owned(),
            "rsx! {\n    label { class: \"label\", r#for: \"x\", \"Name\" }\n}".to_owned(),
        ),
    ];
    let found = misses(&planted);
    assert_eq!(found.len(), 2, "{found:?}");
    let fine = [(
        "components/src/fine.rs".to_owned(),
        "rsx! {\n    label { class: \"label chip-row-label\", \"Name\" }\n    span { class: \"chip-row-label\", \"Sort\" }\n}"
            .to_owned(),
    )];
    let clean = misses(&fine);
    assert_eq!(clean, Vec::<String>::new());
}
