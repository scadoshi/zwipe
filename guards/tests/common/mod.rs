//! Shared helpers for the guard tests: finding the repo's files, splitting
//! Rust source into code, comments and string literals, and reporting
//! offenders as `path:line` lines.

#![allow(
    dead_code,
    reason = "each test binary uses a different slice of the helpers, so the unused set differs per binary"
)]
#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "a test harness: an unreadable file is a failed check, and offsets stay inside the text they index"
)]

use std::collections::BTreeSet;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use regex::Regex;

/// Directory names never walked: build output, VCS data and scratch space,
/// none of it tracked.
const SKIPPED_DIRS: &[&str] = &[
    "target",
    ".git",
    "node_modules",
    "worktrees",
    "_scratch",
    "__pycache__",
    "_staging",
];

/// The repo root, one level above this crate.
pub(crate) fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the guards crate sits inside the repo")
        .to_path_buf()
}

/// Every file under `dir` (relative to the root) whose extension is one of
/// `extensions`, as sorted root-relative paths with `/` separators.
pub(crate) fn files(dir: &str, extensions: &[&str]) -> Vec<String> {
    let root = root();
    let mut found = Vec::new();
    let mut pending = vec![root.join(dir)];
    while let Some(next) = pending.pop() {
        let Ok(entries) = fs::read_dir(&next) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                if !SKIPPED_DIRS.contains(&name.as_str()) {
                    pending.push(path);
                }
            } else if path
                .extension()
                .is_some_and(|ext| extensions.iter().any(|want| ext == *want))
            {
                found.push(relative(&root, &path));
            }
        }
    }
    found.sort();
    found
}

/// `path` relative to `root`, with `/` separators.
fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// The text of a root-relative file.
pub(crate) fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).expect("a walked file reads")
}

/// The parsed `Cargo.toml` in `dir`, relative to the root (`""` for the root).
pub(crate) fn manifest(dir: &str) -> toml::Table {
    let path = if dir.is_empty() {
        "Cargo.toml".to_string()
    } else {
        format!("{dir}/Cargo.toml")
    };
    read(&path).parse().expect("a manifest parses")
}

/// The workspace members from the root `Cargo.toml`.
pub(crate) fn members() -> Vec<String> {
    manifest("")
        .get("workspace")
        .and_then(|workspace| workspace.get("members"))
        .and_then(toml::Value::as_array)
        .expect("the root manifest lists members")
        .iter()
        .filter_map(toml::Value::as_str)
        .map(str::to_string)
        .collect()
}

/// The 1-based line holding byte `offset` of `text`.
pub(crate) fn line_of(text: &str, offset: usize) -> usize {
    text.as_bytes()
        .iter()
        .take(offset)
        .filter(|byte| **byte == b'\n')
        .count()
        + 1
}

/// What a stretch of Rust source is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Anything that is not one of the others.
    Code,
    /// A `//` or `/* */` comment, doc comments included.
    Comment,
    /// A string literal, raw and byte strings included, quotes and all.
    Str,
    /// A char or byte literal.
    Char,
}

/// One stretch of a Rust file, as byte offsets.
#[derive(Debug, Clone)]
pub(crate) struct Span {
    /// What the stretch is.
    pub(crate) kind: Kind,
    /// Its bytes in the file.
    pub(crate) range: Range<usize>,
}

/// A Rust file split into its spans.
#[derive(Debug)]
pub(crate) struct RustFile {
    /// Root-relative path.
    pub(crate) path: String,
    /// The file's text.
    pub(crate) text: String,
    /// The text as code, comments and literals, in order.
    pub(crate) spans: Vec<Span>,
}

impl RustFile {
    /// Reads and splits the root-relative Rust file `path`.
    pub(crate) fn read(path: &str) -> Self {
        let text = read(path);
        let spans = lex(&text);
        Self {
            path: path.to_string(),
            text,
            spans,
        }
    }

    /// The spans of one kind, with their text.
    pub(crate) fn of(&self, kind: Kind) -> impl Iterator<Item = (&Span, &str)> {
        self.spans
            .iter()
            .filter(move |span| span.kind == kind)
            .filter_map(|span| Some((span, self.text.get(span.range.clone())?)))
    }

    /// The text with everything but `keep` blanked to spaces, newlines kept,
    /// so byte offsets and line numbers still match the file.
    pub(crate) fn only(&self, keep: &[Kind]) -> String {
        let mut out = self.text.clone().into_bytes();
        for span in self.spans.iter().filter(|span| !keep.contains(&span.kind)) {
            for byte in out.get_mut(span.range.clone()).into_iter().flatten() {
                if *byte != b'\n' {
                    *byte = b' ';
                }
            }
        }
        String::from_utf8(out).expect("whole chars are blanked, so the text stays UTF-8")
    }

    /// Byte ranges of items under `#[cfg(test)]` or `#[cfg(all(test, ..))]`.
    pub(crate) fn test_ranges(&self) -> Vec<Range<usize>> {
        let code = self.only(&[Kind::Code]);
        let attribute = Regex::new(r"#\[cfg\((?:all\()?test\b").expect("the pattern compiles");
        let mut ranges = Vec::new();
        for found in attribute.find_iter(&code) {
            let rest = code.get(found.end()..).unwrap_or_default();
            let Some(open) = rest.find(['{', ';']) else {
                continue;
            };
            let open = found.end() + open;
            if code.as_bytes().get(open) == Some(&b';') {
                ranges.push(found.start()..open);
                continue;
            }
            let mut depth = 0_usize;
            let mut end = code.len();
            for (at, byte) in code.bytes().enumerate().skip(open) {
                match byte {
                    b'{' => depth += 1,
                    b'}' => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            end = at + 1;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            ranges.push(found.start()..end);
        }
        ranges
    }

    /// Whether the file is test-only: a `tests/` folder or a `tests.rs`.
    pub(crate) fn is_test_file(&self) -> bool {
        self.path.split('/').any(|part| part == "tests") || self.path.ends_with("/tests.rs")
    }
}

/// Splits Rust source into code, comments, string and char literals.
pub(crate) fn lex(text: &str) -> Vec<Span> {
    let bytes = text.as_bytes();
    let mut spans: Vec<Span> = Vec::new();
    let mut code_start = 0;
    let mut at = 0;
    while at < bytes.len() {
        let rest = bytes.get(at..).unwrap_or_default();
        let literal = if rest.starts_with(b"//") {
            Some((Kind::Comment, line_end(bytes, at)))
        } else if rest.starts_with(b"/*") {
            Some((Kind::Comment, block_end(bytes, at)))
        } else if rest.starts_with(b"\"") {
            Some((Kind::Str, string_end(bytes, at + 1)))
        } else if let Some(end) = raw_string_end(bytes, at) {
            Some((Kind::Str, end))
        } else if rest.starts_with(b"'") {
            char_end(bytes, at).map(|end| (Kind::Char, end))
        } else {
            None
        };
        match literal {
            Some((kind, end)) => {
                if code_start < at {
                    spans.push(Span {
                        kind: Kind::Code,
                        range: code_start..at,
                    });
                }
                spans.push(Span {
                    kind,
                    range: at..end,
                });
                at = end;
                code_start = end;
            }
            None => at += char_len(bytes, at),
        }
    }
    if code_start < bytes.len() {
        spans.push(Span {
            kind: Kind::Code,
            range: code_start..bytes.len(),
        });
    }
    spans
}

/// The byte length of the char starting at `at`.
fn char_len(bytes: &[u8], at: usize) -> usize {
    match bytes.get(at) {
        Some(byte) if *byte >= 0xf0 => 4,
        Some(byte) if *byte >= 0xe0 => 3,
        Some(byte) if *byte >= 0xc0 => 2,
        _ => 1,
    }
}

/// The end of a `//` comment: its newline, not included.
fn line_end(bytes: &[u8], at: usize) -> usize {
    bytes
        .iter()
        .skip(at)
        .position(|byte| *byte == b'\n')
        .map_or(bytes.len(), |offset| at + offset)
}

/// The end of a `/* */` comment, nesting included.
fn block_end(bytes: &[u8], at: usize) -> usize {
    let mut depth = 0_usize;
    let mut index = at;
    while index < bytes.len() {
        let rest = bytes.get(index..).unwrap_or_default();
        if rest.starts_with(b"/*") {
            depth += 1;
            index += 2;
        } else if rest.starts_with(b"*/") {
            depth = depth.saturating_sub(1);
            index += 2;
            if depth == 0 {
                return index;
            }
        } else {
            index += 1;
        }
    }
    bytes.len()
}

/// The end of a string whose body starts at `at`, past the closing quote.
fn string_end(bytes: &[u8], at: usize) -> usize {
    let mut index = at;
    while let Some(byte) = bytes.get(index) {
        match byte {
            b'\\' => index += 2,
            b'"' => return index + 1,
            _ => index += 1,
        }
    }
    bytes.len()
}

/// The end of a raw string (`r"..."`, `br#"..."#`) starting at `at`, if one does.
fn raw_string_end(bytes: &[u8], at: usize) -> Option<usize> {
    let starts_word = at == 0
        || bytes
            .get(at - 1)
            .is_some_and(|byte| !byte.is_ascii_alphanumeric() && *byte != b'_');
    if !starts_word {
        return None;
    }
    let mut index = at;
    if matches!(bytes.get(index), Some(b'b' | b'c')) {
        index += 1;
    }
    if bytes.get(index) != Some(&b'r') {
        return None;
    }
    index += 1;
    let hashes = bytes
        .iter()
        .skip(index)
        .take_while(|byte| **byte == b'#')
        .count();
    index += hashes;
    if bytes.get(index) != Some(&b'"') {
        return None;
    }
    let mut closing = vec![b'"'];
    closing.extend(std::iter::repeat_n(b'#', hashes));
    let body = index + 1;
    let end = bytes
        .get(body..)
        .unwrap_or_default()
        .windows(closing.len())
        .position(|window| window == closing.as_slice())
        .map_or(bytes.len(), |offset| body + offset + closing.len());
    Some(end)
}

/// The end of a char literal starting at `at`, or `None` for a lifetime.
fn char_end(bytes: &[u8], at: usize) -> Option<usize> {
    let first = at + 1;
    if bytes.get(first) == Some(&b'\\') {
        let close = bytes
            .iter()
            .skip(first + 2)
            .position(|byte| *byte == b'\'')?;
        return Some(first + 2 + close + 1);
    }
    let after = first + char_len(bytes, first);
    (bytes.get(after) == Some(&b'\'')).then_some(after + 1)
}

/// One rule break: where it is and the text that broke it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Hit {
    /// Root-relative path.
    pub(crate) path: String,
    /// 1-based line.
    pub(crate) line: usize,
    /// The offending text.
    pub(crate) found: String,
}

impl Hit {
    /// A hit at byte `offset` of `text`, the file at `path`. An empty
    /// `found` reports the whole source line instead.
    pub(crate) fn at(path: &str, text: &str, offset: usize, found: &str) -> Self {
        let line = line_of(text, offset);
        let found = if found.is_empty() {
            text.lines().nth(line - 1).unwrap_or_default()
        } else {
            found
        };
        Self {
            path: path.to_string(),
            line,
            found: found.trim().to_string(),
        }
    }
}

/// The failure message: the rule, then one `path:line: found` per hit.
fn report(rule: &str, hits: &[Hit]) -> String {
    let lines: Vec<String> = hits
        .iter()
        .map(|hit| format!("  {}:{}: {}", hit.path, hit.line, hit.found))
        .collect();
    format!("{rule}\n{}", lines.join("\n"))
}

/// Fails with every hit when there are any.
pub(crate) fn assert_clean(rule: &str, mut hits: Vec<Hit>) {
    hits.sort();
    assert!(hits.is_empty(), "{}", report(rule, &hits));
}

/// Fails on a hit in a file not in `known`, and on a `known` file that no
/// longer offends, so the list only shrinks.
pub(crate) fn assert_known(rule: &str, mut hits: Vec<Hit>, known: &[&str]) {
    hits.sort();
    let new: Vec<Hit> = hits
        .iter()
        .filter(|hit| !known.contains(&hit.path.as_str()))
        .cloned()
        .collect();
    assert!(new.is_empty(), "{}", report(rule, &new));
    let offending: BTreeSet<&str> = hits.iter().map(|hit| hit.path.as_str()).collect();
    let fixed: Vec<&&str> = known
        .iter()
        .filter(|path| !offending.contains(**path))
        .collect();
    assert!(
        fixed.is_empty(),
        "these files no longer break the rule; delete them from KNOWN: {fixed:?}\nRule: {rule}"
    );
}

/// Every match of `pattern` in `text`, as hits in the file at `path`.
pub(crate) fn matches(pattern: &Regex, path: &str, text: &str) -> Vec<Hit> {
    pattern
        .find_iter(text)
        .map(|found| Hit::at(path, text, found.start(), found.as_str()))
        .collect()
}

/// Every match of `pattern` inside the given spans, offsets kept from `file`.
pub(crate) fn matches_in<'a>(
    pattern: &Regex,
    file: &RustFile,
    spans: impl Iterator<Item = (&'a Span, &'a str)>,
) -> Vec<Hit> {
    let mut hits = Vec::new();
    for (span, text) in spans {
        for found in pattern.find_iter(text) {
            hits.push(Hit::at(
                &file.path,
                &file.text,
                span.range.start + found.start(),
                found.as_str(),
            ));
        }
    }
    hits
}

/// Compiles a pattern the test owns.
pub(crate) fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a guard pattern compiles")
}
