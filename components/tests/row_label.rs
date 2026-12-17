//! One label style for every labeled row: the label of a chip row (`.chip-row-label`), of a filter
//! section's row (`.label-xs`) and of a Settings row (`.settings-row-label`) takes its size and
//! weight from `--row-label-size` and `--row-label-weight`, set once in magic.css. A rule anywhere
//! else in the sheets the web, the app and zwipe.net load that sets a font size or weight on one of
//! those labels fails here, as does a second place setting either property outside `SCALED`.
//!
//! A rule's subject is the last compound of its selector with `:not()`, `:where()` and `:has()`
//! taken out, so `.settings-row-label .info-button` sizes the button, not the label.

#![expect(
    clippy::expect_used,
    reason = "a test: the shared sheet parser's shadow-rule lookup expects the kit's rule"
)]

#[path = "support/button_scale.rs"]
#[expect(dead_code, reason = "a test: this check uses the sheet parsing only")]
mod button_scale;

use button_scale::{rules, subject_classes};

/// Every sheet the web, the app and zwipe.net load from zwipe's own source.
const SHEETS: [(&str, &str); 14] = [
    ("card_lift.css", include_str!("../assets/card_lift.css")),
    ("deck_page.css", include_str!("../assets/deck_page.css")),
    ("filter.css", include_str!("../assets/filter.css")),
    ("fonts.css", include_str!("../assets/fonts.css")),
    ("guides.css", include_str!("../assets/guides.css")),
    ("magic.css", include_str!("../assets/magic.css")),
    (
        "screens/base.css",
        include_str!("../assets/screens/base.css"),
    ),
    (
        "screens/components.css",
        include_str!("../assets/screens/components.css"),
    ),
    (
        "screens/screens-a.css",
        include_str!("../assets/screens/screens-a.css"),
    ),
    (
        "screens/screens-b.css",
        include_str!("../assets/screens/screens-b.css"),
    ),
    (
        "zwiper-web web.css",
        include_str!("../../zwiper-web/assets/web.css"),
    ),
    (
        "zwiper main.css",
        include_str!("../../zwiper/assets/main.css"),
    ),
    (
        "zwiper dx-components-theme.css",
        include_str!("../../zwiper/assets/dx-components-theme.css"),
    ),
    (
        "zite style.css",
        include_str!("../../zite/assets/style.css"),
    ),
];

/// The classes that label a row.
const LABELS: [&str; 3] = ["chip-row-label", "label-xs", "settings-row-label"];

/// The one rule allowed to size the labels, and the one place the two properties are set.
const HOME: &str = "magic.css";

/// Rules that may set the two properties besides `:root` in magic.css: (sheet, selector, why).
/// Each must still set one, so a stale entry fails.
const SCALED: [(&str, &str, &str); 1] = [(
    "magic.css",
    ".card-proxy",
    "the text card sets its text in em of its own size, so its labels scale with its chips",
)];

/// What a rule's declarations set: (property, value), lowercased.
fn declarations(body: &str) -> Vec<(String, String)> {
    body.split(';')
        .filter_map(|d| d.split_once(':'))
        .map(|(p, v)| (p.trim().to_lowercase(), v.trim().to_lowercase()))
        .collect()
}

/// A selector list's selectors, split at the commas outside parentheses.
fn selectors(list: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0_u32;
    let mut start = 0;
    for (at, ch) in list.char_indices() {
        match ch {
            '(' => depth = depth.saturating_add(1),
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                out.push(list.get(start..at).unwrap_or(""));
                start = at.saturating_add(1);
            }
            _ => {}
        }
    }
    out.push(list.get(start..).unwrap_or(""));
    out
}

/// Every place in `sheets` that breaks the rule, as "sheet: selector { property }".
fn misses(sheets: &[(&str, &str)]) -> Vec<String> {
    let mut found = Vec::new();
    for &(sheet, css) in sheets {
        for (selector, body) in rules(css) {
            let decls = declarations(&body);
            for (property, value) in &decls {
                if matches!(property.as_str(), "--row-label-size" | "--row-label-weight")
                    && (sheet != HOME || selector != ":root")
                    && !SCALED
                        .iter()
                        .any(|&(at, rule, _)| at == sheet && rule == selector)
                {
                    found.push(format!("{sheet}: {selector} {{ {property} }}"));
                }
                let sizes = matches!(property.as_str(), "font" | "font-size" | "font-weight");
                if !sizes {
                    continue;
                }
                let labels = selectors(&selector).iter().any(|s| {
                    subject_classes(s)
                        .iter()
                        .any(|c| LABELS.contains(&c.as_str()))
                });
                let shared = sheet == HOME
                    && matches!(
                        (property.as_str(), value.as_str()),
                        ("font-size", "var(--row-label-size)")
                            | ("font-weight", "var(--row-label-weight)")
                    );
                if labels && !shared {
                    found.push(format!("{sheet}: {selector} {{ {property} }}"));
                }
            }
        }
    }
    found
}

#[test]
fn row_labels_take_their_size_and_weight_from_one_place() {
    let found = misses(&SHEETS);
    assert!(
        found.is_empty(),
        "a row label's size and weight come only from --row-label-size and --row-label-weight, \
         set once on :root in magic.css; set elsewhere:\n{}",
        found.join("\n")
    );
    let home = SHEETS
        .iter()
        .find(|(sheet, _)| *sheet == HOME)
        .map_or("", |(_, css)| css);
    let set = rules(home)
        .into_iter()
        .filter(|(selector, body)| {
            selector == ":root"
                && body.contains("--row-label-size")
                && body.contains("--row-label-weight")
        })
        .count();
    assert_eq!(
        set, 1,
        "magic.css sets --row-label-size and --row-label-weight on :root once"
    );
}

#[test]
fn every_scaled_exception_still_sets_the_size() {
    for (sheet, selector, why) in SCALED {
        let css = SHEETS
            .iter()
            .find(|(name, _)| *name == sheet)
            .map_or("", |(_, css)| css);
        let sets = rules(css)
            .into_iter()
            .any(|(rule, body)| rule == selector && body.contains("--row-label-"));
        assert!(
            sets,
            "{sheet}: {selector} no longer sets a row label property ({why}); drop it from SCALED"
        );
    }
}

#[test]
fn the_check_catches_a_label_sized_elsewhere() {
    let planted = [
        (
            "guides.css",
            ".guide-filter-tags > .chip-row-label { font-size: 0.875rem; }",
        ),
        (
            "filter.css",
            ".card-filter-accordion .label-xs:not(.x) { font-weight: 700; }",
        ),
        (
            "zite style.css",
            ".page .settings-row-label, .x { font: 600 1rem mono; }",
        ),
        ("screens/base.css", ":root { --row-label-size: 1rem; }"),
        ("magic.css", ".chip-row-label { font-size: 12px; }"),
    ];
    for (sheet, css) in planted {
        assert_eq!(misses(&[(sheet, css)]).len(), 1, "missed: {sheet}: {css}");
    }
    let fine = [
        (
            "screens/components.css",
            ".settings-row-label .info-button { font-size: 0.75rem; }",
        ),
        (
            "screens/components.css",
            ":is(.a, .settings-row-label) :is(.info-button, .btn-icon) { font-size: 1px; }",
        ),
        (
            "magic.css",
            ":root :is(.chip-row-label, .label-xs) { font-size: var(--row-label-size); }",
        ),
    ];
    for (sheet, css) in fine {
        assert!(
            misses(&[(sheet, css)]).is_empty(),
            "flagged: {sheet}: {css}"
        );
    }
}
