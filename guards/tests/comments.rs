//! Comment rules over every Rust comment (doc comments included) and, for em
//! dashes, CSS comments too. String literals are not comments.

use std::error::Error;

use guards::{Hit, Kind, SourceFile, clean, files, known, matches_in, read};
use regex::Regex;

/// Every Rust file in the repo, split into spans.
fn rust_files() -> Result<Vec<SourceFile>, Box<dyn Error>> {
    let mut found = Vec::new();
    for path in files("", &["rs"])? {
        found.push(SourceFile::read(&path)?);
    }
    Ok(found)
}

#[test]
fn comments_never_cite_docs() -> Result<(), Box<dyn Error>> {
    let citation = Regex::new(r"\.md\b|zwipe-context|\bcontext/|\bPlan:")?;
    let hits = rust_files()?
        .iter()
        .flat_map(|file| matches_in(&citation, file, file.source.of(Kind::Comment)))
        .collect();
    clean(
        "A code comment explains the code on its own and never points at a doc, plan or zwipe-context file; say the point in the comment or drop it:",
        hits,
    )?;
    Ok(())
}

#[test]
fn comments_carry_no_history_ids() -> Result<(), Box<dyn Error>> {
    let issue = Regex::new(r"(?i)\(#\d{1,4}\)|\bissue #?\d+")?;
    let hex = Regex::new(r"[0-9a-f]{7,12}")?;
    let mut hits = Vec::new();
    for file in rust_files()? {
        hits.extend(matches_in(&issue, &file, file.source.of(Kind::Comment)));
        for (span, text) in file.source.of(Kind::Comment) {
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
                        file.source.text(),
                        span.range.start + found.start(),
                        word,
                    ));
                }
            }
        }
    }
    clean(
        "Comments say what the code does now, with no commit hashes or issue numbers; rewrite each in the present tense without the history:",
        hits,
    )?;
    Ok(())
}

/// zwiper-web's copies of orangui's sheets, which a zwiper-web test keeps
/// byte-identical to orangui: fix them in orangui, then re-copy.
const ORANGUI_COPIES: &[&str] = &[
    "zwiper-web/assets/sheets/03-components.css",
    "zwiper-web/assets/sheets/04-nav-fold.css",
];

#[test]
fn no_em_dashes_in_comments() -> Result<(), Box<dyn Error>> {
    let quoted = Regex::new(r#""[^"\n]*"|`[^`\n]*`"#)?;
    let dash = Regex::new("\u{2014}")?;
    let mut hits = Vec::new();
    for file in rust_files()? {
        for (span, text) in file.source.of(Kind::Comment) {
            let unquoted = quoted.replace_all(text, |found: &regex::Captures<'_>| {
                found
                    .get(0)
                    .map_or_else(String::new, |all| " ".repeat(all.as_str().len()))
            });
            for found in dash.find_iter(&unquoted) {
                hits.push(Hit::at(
                    &file.path,
                    file.source.text(),
                    span.range.start + found.start(),
                    "",
                ));
            }
        }
    }
    let comment = Regex::new(r"(?s)/\*.*?\*/")?;
    for path in files("", &["css"])? {
        let text = read(&path)?;
        for block in comment.find_iter(&text) {
            for found in dash.find_iter(block.as_str()) {
                hits.push(Hit::at(&path, &text, block.start() + found.start(), ""));
            }
        }
    }
    known(
        "No em dashes in comments (quoted MTG type lines aside); reword with a colon, comma, period or parentheses:",
        hits,
        ORANGUI_COPIES,
    )?;
    Ok(())
}
