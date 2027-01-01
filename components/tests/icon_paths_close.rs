//! Every icon Zwipe draws itself is a filled outline, so each of its shapes closes. An open line
//! fills as a wedge or draws nothing: `.action-dock-icon` has no stroke.

#![expect(
    clippy::unwrap_used,
    reason = "a test helper: an unreadable source file fails the test"
)]

use std::fs;
use std::path::{Path, PathBuf};

/// The fold caret, a line that `.card-row-arrow` strokes.
const STROKED: &str = "CARET";

/// Every Rust file under `dir`, in its folders too.
fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(rust_files(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            files.push(path);
        }
    }
    files
}

/// Whether `text` is path data: a move to a number.
fn is_path(text: &str) -> bool {
    text.strip_prefix('M').is_some_and(|rest| {
        rest.trim_start()
            .starts_with(|c: char| c == '-' || c == '.' || c.is_ascii_digit())
    })
}

/// Every string of path data in a `const` of `source`, an array's too, as name and path.
fn const_paths(source: &str) -> Vec<(&str, &str)> {
    source
        .split("const ")
        .skip(1)
        .filter_map(|item| item.split_once(':'))
        .filter(|(name, _)| {
            name.chars()
                .all(|c| c == '_' || c.is_ascii_uppercase() || c.is_ascii_digit())
        })
        .flat_map(|(name, rest)| {
            let value = rest.split_once("\";").map_or(rest, |(value, _)| value);
            let value = value.split_once("];").map_or(value, |(value, _)| value);
            value
                .split('"')
                .skip(1)
                .step_by(2)
                .filter(|text| is_path(text))
                .map(move |path| (name, path))
        })
        .collect()
}

/// The shapes of `path` that no `z` closes.
fn open_shapes(path: &str) -> Vec<&str> {
    path.split(['M', 'm'])
        .skip(1)
        .map(str::trim)
        .filter(|shape| !shape.ends_with(['Z', 'z']))
        .collect()
}

#[test]
fn every_icon_path_constant_closes_each_of_its_shapes() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut seen = Vec::new();
    for file in rust_files(&src) {
        let source = fs::read_to_string(&file).unwrap();
        for (name, path) in const_paths(&source) {
            seen.push(name.to_owned());
            if name != STROKED {
                let open = open_shapes(path);
                assert!(
                    open.is_empty(),
                    "{name} in {} leaves shapes open: {open:?}",
                    file.display()
                );
            }
        }
    }
    for name in [
        "BOOK",
        "CART",
        "FLAG_ON",
        "FOIL_ICON",
        "HAMMER_WRENCH",
        "MINUS",
        "SETS_GLYPH",
        "THUMBS_UP",
        STROKED,
    ] {
        assert!(seen.iter().any(|s| s == name), "{name} is read: {seen:?}");
    }
}

#[test]
fn an_open_line_is_caught() {
    let source =
        "const LINES: [&str; 2] = [\n    \"M1 1H9V9Z\",\n    \"M9 9h10v11H9zM5 15V4h10\",\n];";
    let paths = const_paths(source);
    assert_eq!(paths.len(), 2, "{paths:?}");
    let open: Vec<&str> = paths
        .iter()
        .flat_map(|(_, path)| open_shapes(path))
        .collect();
    assert_eq!(open, ["5 15V4h10"]);
}
