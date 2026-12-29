//! A box the user types in never has its bound text drawn back over it: Dioxus writes a bound
//! `value` on every draw, and the app's draws run behind its keyboard, so a fast burst would lose
//! letters. A new box takes the kit's `TextInput`, a `CompactField` or `use_typed_text`.

#![expect(
    clippy::unwrap_used,
    reason = "a test: a source file it cannot read fails it"
)]

use std::fs;
use std::path::{Path, PathBuf};

/// The boxes that bind their text, with how many each file has: the exported list, which is read
/// only, and two that kept every letter of 20 bursts on a busy machine (the deck form's card boxes
/// and the filter's exact mana value).
const BOUND: [(&str, usize); 3] = [
    ("card_filter/rows.rs", 1),
    ("deck_form/slot_field.rs", 1),
    ("export_drawer.rs", 1),
];

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// Whether the element whose own attributes open `rest` binds its text: a `value` attribute,
/// unquoted, before the element's first child or its end.
fn binds_text(rest: &str) -> bool {
    let mut depth = 1_usize;
    for line in rest.lines() {
        let line = line.trim();
        if depth == 1 && (line.starts_with("value:") || line == "value,") {
            return true;
        }
        depth = depth.saturating_add(line.matches('{').count());
        depth = depth.saturating_sub(line.matches('}').count());
        if depth == 0 {
            break;
        }
    }
    false
}

#[test]
fn only_the_listed_boxes_bind_their_text() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for dir in ["components/src", "zwiper/src", "zwiper-web/src", "zite/src"] {
        sources(&root.join(dir), &mut files);
    }
    let mut bound: Vec<(String, usize)> = files
        .iter()
        .filter_map(|path| {
            let source = fs::read_to_string(path).unwrap();
            let count = [" input {", " textarea {"]
                .iter()
                .flat_map(|tag| source.split(tag).skip(1))
                .filter(|rest| binds_text(rest))
                .count();
            let name = path.strip_prefix(root.join("components/src"));
            let name = name.unwrap_or(path).display().to_string();
            (count > 0).then_some((name, count))
        })
        .collect();
    bound.sort();
    let listed: Vec<(String, usize)> = BOUND.map(|(f, n)| (f.to_owned(), n)).to_vec();
    assert_eq!(bound, listed);
}
