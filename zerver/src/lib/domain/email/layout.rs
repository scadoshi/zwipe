//! The look every Zwipe email shares: one centered 480px column in JetBrains Mono, light body
//! text, a smaller line for links and a small muted footer. Each block carries its styles inline,
//! since mail clients drop most `<style>` rules.
//!
//! The functions take HTML: escape any user value before it goes in.

/// The font stack on every element.
const FONT: &str = "'JetBrains Mono','SF Mono',Menlo,Consolas,'Courier New',monospace";

/// The space under a body paragraph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gap {
    /// None: the last paragraph before a footer or link.
    None,
    /// A line's worth, under a greeting.
    Line,
    /// A blank line, between paragraphs.
    Paragraph,
    /// A wide gap, before a link.
    Section,
}

impl Gap {
    /// The bottom margin.
    fn margin(self) -> &'static str {
        match self {
            Self::None => "0",
            Self::Line => "0.5rem",
            Self::Paragraph => "1rem",
            Self::Section => "2rem",
        }
    }
}

/// The whole email: `blocks` in the centered column, under `title`.
#[must_use]
pub fn page(title: &str, blocks: &[String]) -> String {
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width,initial-scale=1">
  <title>{title}</title>
  <link href="https://fonts.googleapis.com/css2?family=JetBrains+Mono:wght@300;400;700&display=swap" rel="stylesheet">
  <style>
    body, p, a, span, div {{
      font-family: {font} !important;
    }}
  </style>
</head>
<body style="margin:0;padding:0;font-family:{FONT};">
  <div style="max-width:480px;margin:0 auto;padding:3rem 2rem;font-family:{FONT};">

{blocks}

  </div>
</body>
</html>
"#,
        font = FONT.replace(',', ", "),
        blocks = blocks.join("\n\n"),
    )
}

/// A body paragraph of `html`, with `gap` under it.
#[must_use]
pub fn paragraph(html: &str, gap: Gap) -> String {
    format!(
        r#"    <p style="font-family:{FONT};font-size:0.95rem;font-weight:300;line-height:1.6;margin:0 0 {} 0;">{html}</p>"#,
        gap.margin()
    )
}

/// `text` a step heavier than the body around it, for a value the reader should catch.
#[must_use]
pub fn emphasis(text: &str) -> String {
    format!(r#"<span style="font-family:{FONT};font-weight:400;">{text}</span>"#)
}

/// A link to `href` reading `text`.
#[must_use]
pub fn link(href: &str, text: &str) -> String {
    format!(r#"<a href="{href}" style="font-family:{FONT};">{text}</a>"#)
}

/// A line holding only a link to `href` that reads as the address itself, in a smaller size that
/// breaks anywhere so a long address never widens the column.
#[must_use]
pub fn link_line(href: &str) -> String {
    format!(
        r#"    <p style="font-family:{FONT};font-size:0.85rem;line-height:1.6;margin:0;word-break:break-all;">{}</p>"#,
        link(href, href)
    )
}

/// [`link_line`] with `gap` under it, for a link the text goes on after.
#[must_use]
pub fn link_line_above(href: &str, gap: Gap) -> String {
    format!(
        r#"    <p style="font-family:{FONT};font-size:0.85rem;line-height:1.6;margin:0 0 {} 0;word-break:break-all;">{}</p>"#,
        gap.margin(),
        link(href, href)
    )
}

/// A bulleted list of `items` (each HTML) in the body style, with `gap` under it.
#[must_use]
pub fn list(items: &[String], gap: Gap) -> String {
    let items: String = items
        .iter()
        .map(|item| format!(r#"      <li style="font-family:{FONT};margin:0;">{item}</li>"#))
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        r#"    <ul style="font-family:{FONT};font-size:0.95rem;font-weight:300;line-height:1.6;margin:0 0 {} 0;padding:0 0 0 1.25rem;">
{items}
    </ul>"#,
        gap.margin()
    )
}

/// The small muted line closing the email.
#[must_use]
pub fn footer(html: &str) -> String {
    format!(
        r#"    <p style="font-family:{FONT};font-size:0.75rem;line-height:1.6;margin:2.5rem 0 0 0;opacity:0.5;">{html}</p>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_holds_its_title_and_blocks_in_the_column() {
        let html = page("Hello", &[paragraph("Hi,", Gap::Line), footer("Bye")]);
        assert!(html.starts_with("<!DOCTYPE html>"), "{html}");
        assert!(html.contains("<title>Hello</title>"), "{html}");
        assert!(
            html.contains("max-width:480px;margin:0 auto;padding:3rem 2rem;"),
            "{html}"
        );
        assert!(html.contains("margin:0 0 0.5rem 0;\">Hi,</p>"), "{html}");
        assert!(html.contains("opacity:0.5;\">Bye</p>"), "{html}");
        assert!(
            html.contains("font-family: 'JetBrains Mono', 'SF Mono', Menlo"),
            "{html}"
        );
    }

    #[test]
    fn each_gap_sets_its_margin() {
        for (gap, margin) in [
            (Gap::None, "margin:0 0 0 0;"),
            (Gap::Line, "margin:0 0 0.5rem 0;"),
            (Gap::Paragraph, "margin:0 0 1rem 0;"),
            (Gap::Section, "margin:0 0 2rem 0;"),
        ] {
            assert!(paragraph("x", gap).contains(margin), "{gap:?}");
        }
    }

    #[test]
    fn a_list_holds_each_item_in_the_body_style() {
        let html = list(&["one".to_owned(), "two".to_owned()], Gap::Paragraph);
        assert!(
            html.contains("font-size:0.95rem;font-weight:300;"),
            "{html}"
        );
        assert!(html.contains("margin:0 0 1rem 0;"), "{html}");
        assert!(html.contains(";margin:0;\">one</li>\n"), "{html}");
        assert!(html.contains(">two</li>\n    </ul>"), "{html}");
    }

    #[test]
    fn a_link_line_reads_as_its_address() {
        let line = link_line("https://zwipe.net/verify/abc");
        assert!(
            line.contains(r#"<a href="https://zwipe.net/verify/abc" style="#),
            "{line}"
        );
        assert!(line.contains(">https://zwipe.net/verify/abc</a>"), "{line}");
        assert!(line.contains("word-break:break-all;"), "{line}");
    }
}
