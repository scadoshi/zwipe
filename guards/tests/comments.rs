//! Comment rules over every Rust comment (doc comments included) and, for em
//! dashes, CSS comments too. String literals are not comments.

mod common;

use common::{Hit, Kind, RustFile, assert_clean, assert_known, files, matches_in, read, regex};

/// Every Rust file in the repo, split into spans.
fn rust_files() -> Vec<RustFile> {
    files("", &["rs"])
        .iter()
        .map(|path| RustFile::read(path))
        .collect()
}

#[test]
fn comments_never_cite_docs() {
    let citation = regex(r"\.md\b|zwipe-context|\bcontext/|\bPlan:");
    let hits = rust_files()
        .iter()
        .flat_map(|file| matches_in(&citation, file, file.of(Kind::Comment)))
        .collect();
    assert_clean(
        "A code comment explains the code on its own and never points at a doc, plan or zwipe-context file; say the point in the comment or drop it:",
        hits,
    );
}

#[test]
fn comments_carry_no_history_ids() {
    let issue = regex(r"(?i)\(#\d{1,4}\)|\bissue #?\d+");
    let hex = regex(r"[0-9a-f]{7,12}");
    let mut hits = Vec::new();
    for file in rust_files() {
        hits.extend(matches_in(&issue, &file, file.of(Kind::Comment)));
        for (span, text) in file.of(Kind::Comment) {
            for found in hex.find_iter(text) {
                let before = text
                    .get(..found.start())
                    .and_then(|head| head.chars().last());
                let after = text.get(found.end()..).and_then(|tail| tail.chars().next());
                let bounded = |c: Option<char>| {
                    c.is_none_or(|c| {
                        !c.is_ascii_alphanumeric() && !matches!(c, '-' | '#' | '_' | '/' | '.')
                    })
                };
                let word = found.as_str();
                let mixed = word.chars().any(|c| c.is_ascii_digit())
                    && word.chars().any(|c| c.is_ascii_lowercase());
                if mixed && bounded(before) && bounded(after) {
                    hits.push(Hit::at(
                        &file.path,
                        &file.text,
                        span.range.start + found.start(),
                        word,
                    ));
                }
            }
        }
    }
    assert_clean(
        "Comments say what the code does now, with no commit hashes or issue numbers; rewrite each in the present tense without the history:",
        hits,
    );
}

/// zwiper-web's copies of orangui's sheets, which a zwiper-web test keeps
/// byte-identical to orangui: fix them in orangui, then re-copy.
const ORANGUI_COPIES: &[&str] = &[
    "zwiper-web/assets/sheets/03-components.css",
    "zwiper-web/assets/sheets/04-nav-fold.css",
];

#[test]
fn no_em_dashes_in_comments() {
    let quoted = regex(r#""[^"\n]*"|`[^`\n]*`"#);
    let dash = regex("\u{2014}");
    let mut hits = Vec::new();
    for file in rust_files() {
        for (span, text) in file.of(Kind::Comment) {
            let unquoted = quoted.replace_all(text, |found: &regex::Captures<'_>| {
                found
                    .get(0)
                    .map_or_else(String::new, |all| " ".repeat(all.as_str().len()))
            });
            for found in dash.find_iter(&unquoted) {
                hits.push(Hit::at(
                    &file.path,
                    &file.text,
                    span.range.start + found.start(),
                    "",
                ));
            }
        }
    }
    let comment = regex(r"(?s)/\*.*?\*/");
    for path in files("", &["css"]) {
        let text = read(&path);
        for block in comment.find_iter(&text) {
            for found in dash.find_iter(block.as_str()) {
                hits.push(Hit::at(&path, &text, block.start() + found.start(), ""));
            }
        }
    }
    assert_known(
        "No em dashes in comments (quoted MTG type lines aside); reword with a colon, comma, period or parentheses:",
        hits,
        ORANGUI_COPIES,
    );
}
