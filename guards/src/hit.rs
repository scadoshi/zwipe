//! One rule break and the ways to find them.

use regex::Regex;

use crate::repo::SourceFile;
use crate::source::{Span, line_of};

/// One rule break: where it is and the text that broke it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Hit {
    /// The root-relative path.
    pub path: String,
    /// The 1-based line.
    pub line: usize,
    /// The offending text, trimmed.
    pub found: String,
}

impl Hit {
    /// A hit at byte `offset` of `text`, the file at `path`. An empty `found`
    /// reports the whole source line instead.
    #[must_use]
    pub fn at(path: &str, text: &str, offset: usize, found: &str) -> Self {
        let line = line_of(text, offset);
        let found = if found.is_empty() {
            text.lines().nth(line.saturating_sub(1)).unwrap_or_default()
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

/// Every match of `pattern` in `text`, as hits in the file at `path`.
#[must_use]
pub fn matches(pattern: &Regex, path: &str, text: &str) -> Vec<Hit> {
    pattern
        .find_iter(text)
        .map(|found| Hit::at(path, text, found.start(), found.as_str()))
        .collect()
}

/// Every match of `pattern` inside the given spans of `file`, with lines
/// counted in the whole file.
pub fn matches_in<'a>(
    pattern: &Regex,
    file: &SourceFile,
    spans: impl IntoIterator<Item = (&'a Span, &'a str)>,
) -> Vec<Hit> {
    let mut hits = Vec::new();
    for (span, text) in spans {
        for found in pattern.find_iter(text) {
            hits.push(Hit::at(
                &file.path,
                file.source.text(),
                span.range.start.saturating_add(found.start()),
                found.as_str(),
            ));
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::{Kind, Source};

    #[test]
    fn a_hit_names_its_line_and_text() {
        let hit = Hit::at("a.rs", "one\n  two three\n", 8, "three");
        assert_eq!(hit.line, 2);
        assert_eq!(hit.found, "three");
    }

    #[test]
    fn an_empty_found_reports_the_whole_line_trimmed() {
        let hit = Hit::at("a.rs", "one\n  two three  \n", 6, "");
        assert_eq!(hit.found, "two three");
    }

    #[test]
    fn matches_in_counts_lines_from_the_file_start() {
        let file = SourceFile {
            path: "a.rs".to_string(),
            source: Source::new("fn a() {}\n// grey\nlet s = \"grey\";".to_string()),
        };
        let grey = Regex::new("grey").unwrap();
        let hits = matches_in(&grey, &file, file.source.of(Kind::Comment));
        assert_eq!(
            hits,
            vec![Hit {
                path: "a.rs".to_string(),
                line: 2,
                found: "grey".to_string(),
            }]
        );
    }
}
