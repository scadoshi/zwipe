//! Rust source split into code, comments and literals by rustc's own lexer.

use std::iter;
use std::ops::Range;

use ra_ap_rustc_lexer::{FrontmatterAllowed, LiteralKind, TokenKind};

/// What a stretch of Rust source is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Anything that is not one of the others, whitespace, numbers and
    /// lifetimes included.
    Code,
    /// A `//` or `/* */` comment, doc comments included.
    Comment,
    /// A string literal with its quotes and any `b`, `c` or `r#` prefix.
    Str,
    /// A char or byte literal with its quotes.
    Char,
}

/// One stretch of a Rust file, as byte offsets into its text.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Span {
    /// What the stretch is.
    pub kind: Kind,
    /// Its bytes in the text. Spans are in order, touch end to end and cover
    /// the whole text; neighboring code merges into one span.
    pub range: Range<usize>,
}

/// Rust source text and its spans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    text: String,
    spans: Vec<Span>,
}

impl Source {
    /// Splits `text` into spans.
    #[must_use]
    pub fn new(text: String) -> Self {
        let spans = lex(&text);
        Self { text, spans }
    }

    /// The full text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Every span, in order.
    #[must_use]
    pub fn spans(&self) -> &[Span] {
        &self.spans
    }

    /// The spans of one kind, with their text.
    pub fn of(&self, kind: Kind) -> impl Iterator<Item = (&Span, &str)> {
        self.spans
            .iter()
            .filter(move |span| span.kind == kind)
            .filter_map(|span| Some((span, self.text.get(span.range.clone())?)))
    }

    /// The text with every span not in `keep` blanked to spaces, one space
    /// per byte and newlines kept, so offsets and line numbers still match.
    #[must_use]
    pub fn only(&self, keep: &[Kind]) -> String {
        let mut out = String::with_capacity(self.text.len());
        for span in &self.spans {
            let text = self.text.get(span.range.clone()).unwrap_or_default();
            if keep.contains(&span.kind) {
                out.push_str(text);
                continue;
            }
            for c in text.chars() {
                if c == '\n' {
                    out.push('\n');
                } else {
                    out.extend(iter::repeat_n(' ', c.len_utf8()));
                }
            }
        }
        out
    }

    /// Byte ranges of items under `#[cfg(test)]` or `#[cfg(all(test, ..))]`,
    /// from the attribute through the item's end.
    #[must_use]
    pub fn test_ranges(&self) -> Vec<Range<usize>> {
        const OPEN: &str = "#[cfg(";
        let code = self.only(&[Kind::Code]);
        let mut ranges = Vec::new();
        for (start, _) in code.match_indices(OPEN) {
            let after = start.saturating_add(OPEN.len());
            let rest = code.get(after..).unwrap_or_default();
            let inner = rest.strip_prefix("all(").unwrap_or(rest);
            let Some(tail) = inner.strip_prefix("test") else {
                continue;
            };
            if tail.starts_with(|c: char| c.is_alphanumeric() || c == '_') {
                continue;
            }
            ranges.push(start..item_end(&code, start));
        }
        ranges
    }
}

/// The end of the item whose attribute starts at `start` in `code`: past the
/// first `;` outside all brackets, or past the `}` that brings them back to
/// none (and a `;` right after it, as in `use a::{b, c};`), or the end of
/// `code` if neither comes.
fn item_end(code: &str, start: usize) -> usize {
    let mut depth = 0_usize;
    for (at, byte) in code.bytes().enumerate().skip(start) {
        match byte {
            b';' if depth == 0 => return at.saturating_add(1),
            b'(' | b'[' | b'{' => depth = depth.saturating_add(1),
            b')' | b']' => depth = depth.saturating_sub(1),
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    let end = at.saturating_add(1);
                    let rest = code.get(end..).unwrap_or_default();
                    let gap = rest.len().saturating_sub(rest.trim_start().len());
                    return if rest.trim_start().starts_with(';') {
                        end.saturating_add(gap).saturating_add(1)
                    } else {
                        end
                    };
                }
            }
            _ => {}
        }
    }
    code.len()
}

/// The 1-based line holding byte `offset` of `text`.
#[must_use]
pub fn line_of(text: &str, offset: usize) -> usize {
    text.bytes()
        .take(offset)
        .filter(|byte| *byte == b'\n')
        .count()
        .saturating_add(1)
}

/// Splits `text` into spans with rustc's lexer, merging neighboring code.
fn lex(text: &str) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    let mut start = 0_usize;
    for token in ra_ap_rustc_lexer::tokenize(text, FrontmatterAllowed::No) {
        let len = usize::try_from(token.len).unwrap_or(usize::MAX);
        let end = start.saturating_add(len).min(text.len());
        let kind = kind_of(token.kind);
        match spans.last_mut() {
            Some(last) if kind == Kind::Code && last.kind == Kind::Code => last.range.end = end,
            _ => spans.push(Span {
                kind,
                range: start..end,
            }),
        }
        start = end;
    }
    spans
}

/// The span kind of one rustc token.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "rustc's token enum: every kind but comments and literals is code"
)]
fn kind_of(token: TokenKind) -> Kind {
    match token {
        TokenKind::LineComment { .. } | TokenKind::BlockComment { .. } => Kind::Comment,
        TokenKind::Literal { kind, .. } => match kind {
            LiteralKind::Char { .. } | LiteralKind::Byte { .. } => Kind::Char,
            LiteralKind::Str { .. }
            | LiteralKind::ByteStr { .. }
            | LiteralKind::CStr { .. }
            | LiteralKind::RawStr { .. }
            | LiteralKind::RawByteStr { .. }
            | LiteralKind::RawCStr { .. } => Kind::Str,
            LiteralKind::Int { .. } | LiteralKind::Float { .. } => Kind::Code,
        },
        _ => Kind::Code,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The spans of `text` as (kind, text) pairs, after checking they cover
    /// the text end to end.
    fn split(text: &str) -> Vec<(Kind, &str)> {
        let source = Source::new(text.to_string());
        let mut at = 0;
        for span in source.spans() {
            assert_eq!(span.range.start, at, "spans touch end to end in {text:?}");
            at = span.range.end;
        }
        assert_eq!(at, text.len(), "spans cover all of {text:?}");
        source
            .spans()
            .iter()
            .map(|span| (span.kind, &text[span.range.clone()]))
            .collect()
    }

    /// The text of every span of `kind` in `text`.
    fn texts(text: &str, kind: Kind) -> Vec<&str> {
        split(text)
            .into_iter()
            .filter(|(found, _)| *found == kind)
            .map(|(_, text)| text)
            .collect()
    }

    #[test]
    fn splits_code_strings_and_comments_in_order() {
        assert_eq!(
            split("let x = \"a\"; // note\nf();"),
            vec![
                (Kind::Code, "let x = "),
                (Kind::Str, "\"a\""),
                (Kind::Code, "; "),
                (Kind::Comment, "// note"),
                (Kind::Code, "\nf();"),
            ]
        );
    }

    #[test]
    fn every_comment_form_is_a_comment() {
        let text = "// line\n/// doc\n//! inner\n/* block */\n/** doc block */\nx";
        assert_eq!(
            texts(text, Kind::Comment),
            vec![
                "// line",
                "/// doc",
                "//! inner",
                "/* block */",
                "/** doc block */"
            ]
        );
    }

    #[test]
    fn block_comments_nest() {
        assert_eq!(
            texts("/* a /* b */ c */ x", Kind::Comment),
            vec!["/* a /* b */ c */"]
        );
    }

    #[test]
    fn comment_markers_inside_strings_stay_strings() {
        let text = r#"let url = "https://zwipe.net"; let glob = "/* x */";"#;
        assert_eq!(texts(text, Kind::Comment), Vec::<&str>::new());
        assert_eq!(
            texts(text, Kind::Str),
            vec!["\"https://zwipe.net\"", "\"/* x */\""]
        );
    }

    #[test]
    fn quotes_inside_comments_stay_comments() {
        let text = "// say \"hi\" and 'x'\ny";
        assert_eq!(texts(text, Kind::Comment), vec!["// say \"hi\" and 'x'"]);
        assert_eq!(texts(text, Kind::Str), Vec::<&str>::new());
        assert_eq!(texts(text, Kind::Char), Vec::<&str>::new());
    }

    #[test]
    fn escaped_quotes_do_not_end_a_string() {
        assert_eq!(
            texts(r#"f("a \" // b", "\\");"#, Kind::Str),
            vec![r#""a \" // b""#, r#""\\""#]
        );
    }

    #[test]
    fn prefixed_and_raw_strings_are_one_span_each() {
        let text = r###"(b"bytes", c"c", r"raw", r#"a "quoted" b"#, br##"x"#y"##, cr"z")"###;
        assert_eq!(
            texts(text, Kind::Str),
            vec![
                r#"b"bytes""#,
                r#"c"c""#,
                r#"r"raw""#,
                r##"r#"a "quoted" b"#"##,
                r###"br##"x"#y"##"###,
                r#"cr"z""#,
            ]
        );
    }

    #[test]
    fn char_and_byte_literals_are_chars() {
        let text = r#"['a', '"', '\'', '\\', '\u{b7}', 'é', b'x', b'\n']"#;
        assert_eq!(
            texts(text, Kind::Char),
            vec![
                "'a'",
                "'\"'",
                r"'\''",
                r"'\\'",
                r"'\u{b7}'",
                "'é'",
                "b'x'",
                r"b'\n'"
            ]
        );
        assert_eq!(texts(text, Kind::Str), Vec::<&str>::new());
    }

    #[test]
    fn lifetimes_and_labels_are_code() {
        let text = "fn f<'a, 'b>(x: &'a str) -> &'static str { 'outer: loop { break 'outer; } }";
        assert_eq!(split(text), vec![(Kind::Code, text)]);
    }

    #[test]
    fn raw_identifiers_and_numbers_are_code() {
        let text = "let r#type = 0x1f_u8 + 1e5 as u8 + r;";
        assert_eq!(split(text), vec![(Kind::Code, text)]);
    }

    #[test]
    fn unterminated_literals_run_to_the_end() {
        assert_eq!(texts("x /* open", Kind::Comment), vec!["/* open"]);
        assert_eq!(texts("x \"open\n", Kind::Str), vec!["\"open\n"]);
    }

    #[test]
    fn only_blanks_other_kinds_and_keeps_offsets() {
        let source = Source::new("a(\"é\") // ñ\nb".to_string());
        let code = source.only(&[Kind::Code]);
        assert_eq!(code.len(), source.text().len());
        assert_eq!(code, "a(    )      \nb");
        assert_eq!(source.only(&[Kind::Str]), "  \"é\"       \n ");
    }

    #[test]
    fn of_returns_each_span_with_its_text() {
        let source = Source::new("x // a\ny // b".to_string());
        let comments: Vec<(usize, &str)> = source
            .of(Kind::Comment)
            .map(|(span, text)| (span.range.start, text))
            .collect();
        assert_eq!(comments, vec![(2, "// a"), (9, "// b")]);
    }

    #[test]
    fn test_ranges_cover_the_test_module_to_its_closing_brace() {
        let text = "fn live() {}\n#[cfg(test)]\nmod tests {\n    fn t() { let s = \"}\"; }\n}\nfn after() {}";
        let source = Source::new(text.to_string());
        let ranges = source.test_ranges();
        assert_eq!(ranges.len(), 1);
        let covered = &text[ranges[0].clone()];
        assert!(covered.starts_with("#[cfg(test)]"), "{covered:?}");
        assert!(covered.ends_with("; }\n}"), "{covered:?}");
    }

    #[test]
    fn test_ranges_end_a_bodyless_item_at_its_semicolon() {
        let text = "#[cfg(all(test, feature = \"x\"))]\nuse helpers::{a, b};\nfn live() {}";
        let source = Source::new(text.to_string());
        let ranges = source.test_ranges();
        assert_eq!(ranges.len(), 1);
        assert_eq!(
            &text[ranges[0].clone()],
            "#[cfg(all(test, feature = \"x\"))]\nuse helpers::{a, b};"
        );
    }

    #[test]
    fn test_ranges_keep_semicolons_inside_brackets() {
        let text = "#[cfg(test)]\nconst SIZES: [u8; 2] = [1, 2];\nfn live() {}";
        let source = Source::new(text.to_string());
        let ranges = source.test_ranges();
        assert_eq!(
            &text[ranges[0].clone()],
            "#[cfg(test)]\nconst SIZES: [u8; 2] = [1, 2];"
        );
    }

    #[test]
    fn test_ranges_skip_other_cfgs_and_cfgs_in_comments() {
        let text = "#[cfg(testing)] fn a() {}\n#[cfg(not(test))] fn b() {}\n// #[cfg(test)] mod c {}\nlet s = \"#[cfg(test)] {}\";";
        assert_eq!(
            Source::new(text.to_string()).test_ranges(),
            Vec::<Range<usize>>::new()
        );
    }

    #[test]
    fn line_of_counts_newlines_before_the_offset() {
        let text = "a\nb\nc";
        assert_eq!(line_of(text, 0), 1);
        assert_eq!(line_of(text, 1), 1);
        assert_eq!(line_of(text, 2), 2);
        assert_eq!(line_of(text, 4), 3);
        assert_eq!(line_of(text, 99), 3);
    }
}
