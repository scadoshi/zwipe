//! Markdown rules over every tracked Markdown file.

mod common;

use common::{Hit, assert_clean, files, read};

#[test]
fn no_em_dashes_in_markdown() {
    let mut hits = Vec::new();
    for path in files("", &["md"]) {
        let text = read(&path);
        let mut in_fence = false;
        for (number, line) in (1..).zip(text.lines()) {
            let trimmed = line.trim_start();
            if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                in_fence = !in_fence;
            } else if !in_fence && line.contains('\u{2014}') {
                hits.push(Hit {
                    path: path.clone(),
                    line: number,
                    found: line.trim().to_string(),
                });
            }
        }
    }
    assert_clean(
        "No em dashes in Markdown outside code fences; reword with a colon, comma, period or parentheses:",
        hits,
    );
}

#[test]
fn skills_have_frontmatter() {
    let mut broken = Vec::new();
    for path in files(".claude/skills", &["md"]) {
        if !path.ends_with("/SKILL.md") {
            continue;
        }
        let text = read(&path);
        let mut lines = text.lines();
        let opens = lines.next() == Some("---");
        let header: Vec<&str> = lines.by_ref().take_while(|line| *line != "---").collect();
        let closes = text.lines().skip(1).any(|line| line == "---");
        let has = |key: &str| header.iter().any(|line| line.starts_with(key));
        if !(opens && closes && has("name:") && has("description:")) {
            broken.push(path);
        }
    }
    assert!(
        broken.is_empty(),
        "A SKILL.md opens with YAML frontmatter: `---`, a `name:` line, a `description:` line, then `---`:\n  {}",
        broken.join("\n  ")
    );
}
