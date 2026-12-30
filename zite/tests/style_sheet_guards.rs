//! Declarations in zwipe.net's sheet that guard an accessibility rule. The sheet has one table of
//! rows, and one test checks every row of it.

#[path = "../../components/tests/support/sheet_rows.rs"]
#[expect(
    dead_code,
    reason = "a shared test helper: this sheet has no Lacks rows"
)]
mod sheet_rows;

use sheet_rows::{Row, Want};

const STYLE_ROWS: &[Row] = &[
    (
        "",
        ".feed",
        Want::Has("max-width: var(--reading-max);"),
        "the feed pages read in the reading column",
    ),
    (
        "",
        ".page:has(.guide-index-head, .guide-content, .changelog)",
        Want::Has("max-width: calc(var(--reading-max) + 2 * var(--zite-gutter));"),
        "the guides and the changelog read in the reading column",
    ),
    (
        "",
        ".form-group input",
        Want::Has("border: 1px solid var(--ink-text-muted, var(--text-muted));"),
        "contrast: a field's edge, all that shows it on a panel of its fill, holds 4.5:1 on every \
         theme",
    ),
    (
        "",
        ".form-group input:focus",
        Want::Has("border-color: var(--accent-primary);"),
        "focus ring: a focused field keeps its accent border",
    ),
    (
        "",
        ".page.zite-sets:has(~ .zite-layer > .zite-set-dock)",
        Want::Has("padding-bottom: 5rem;"),
        "a set page's dock sits beside the page, whose entrance would carry it off the window",
    ),
];

#[test]
fn the_site_sheet_keeps_its_guarded_rules() {
    sheet_rows::check("style.css", include_str!("../assets/style.css"), STYLE_ROWS);
}

/// A feed section's foot.
const SECTION_ROWS: &[Row] = &[
    (
        "",
        ".feed .feed-section > :last-child",
        Want::Has("margin-bottom: 0;"),
        "the gap over a heading is 24px whether the section above ends in text or a button",
    ),
    (
        "",
        ".feed .feed-section > div:last-child > :last-child",
        Want::Has("margin-bottom: 0;"),
        "the gap is 24px under text that sits in a div, as the privacy policy's does",
    ),
    (
        "",
        ".feed .feed-section > div:last-child > ul:last-child > li:last-child",
        Want::Has("margin-bottom: 0;"),
        "the gap is 24px under a list",
    ),
];

#[test]
fn a_section_s_last_line_adds_nothing_to_the_gap() {
    sheet_rows::check(
        "style.css",
        include_str!("../assets/style.css"),
        SECTION_ROWS,
    );
}
