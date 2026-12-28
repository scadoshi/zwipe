//! Every horizontal bar chart draws the same rows. A chart is one `chart-rows` grid of
//! `chart-row`s, and `magic.css` sets a row's height, its bar's height, its type and its gaps
//! once, from four variables. The label column is as wide as the chart's own widest label and
//! the bar keeps at least half the chart. A chart that styles its own rows inline fails here,
//! and so does a host that forces a label or count width on the charts inside it.

#[path = "support/sheet_rows.rs"]
mod sheet_rows;

use std::fs;
use std::path::Path;

use components::{
    Bar, BarChart, BarOrientation, ColorBars, ColorBarsGhost, DrawOdds, ManaFulfillment,
};
use dioxus::prelude::*;
use sheet_rows::{Row, Want};
use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_core::domain::deck::deck_metrics::ManaBalanceRow;
use zwipe_ui::colors::Bar as ColorBar;

/// The variables every row reads.
const ROW_VARIABLES: [&str; 4] = [
    "--chart-row-h:",
    "--chart-bar-h:",
    "--chart-text:",
    "--chart-gap:",
];

/// Widths a host once forced on every chart inside it.
const HOST_WIDTHS: [&str; 3] = ["--chart-label-w", "--chart-count-w", "--chart-own-label-w"];

/// The classes of a row and its parts.
const ROW_PARTS: [&str; 8] = [
    "chart-rows",
    "chart-row",
    "chart-row-label",
    "chart-row-count",
    "chart-chip-label",
    "chart-track",
    "chart-fill",
    "color-bar-fill",
];

/// What a row part may set inline: a bar's share, color and entrance delay.
const INLINE_ALLOWED: [&str; 3] = ["width", "background-color", "animation-delay"];

/// Sheets outside this crate that hold charts, from this crate's root.
const HOST_SHEETS: [&str; 2] = ["../zwiper-web/assets/web.css", "../zwiper/assets/main.css"];

const ROWS: &[Row] = &[
    (
        "",
        ".chart-rows",
        Want::Has("grid-template-columns: minmax(0, max-content) minmax(50%, 1fr) auto;"),
        "the label column fits the chart's own widest label and the bar keeps half the chart",
    ),
    (
        "",
        ".chart-rows",
        Want::Lacks("--chart-label-w"),
        "no host's width stands in for the chart's own",
    ),
    (
        "",
        ".chart-rows",
        Want::Has("column-gap: var(--chart-gap);"),
        "one gap from label to bar and from bar to count",
    ),
    (
        "",
        ".chart-row",
        Want::Has("grid-template-columns: subgrid;"),
        "every row shares its chart's columns",
    ),
    (
        "",
        ".chart-row",
        Want::Has("height: var(--chart-row-h);"),
        "every row is one height, so every chart steps alike",
    ),
    (
        "",
        ".chart-row-count",
        Want::Has("font-size: var(--chart-text);"),
        "labels and counts share one size",
    ),
    (
        "",
        ".chart-row-count",
        Want::Has("font-variant-numeric: tabular-nums;"),
        "counts line up digit under digit",
    ),
    (
        "",
        ".chart-row-label",
        Want::Has("text-overflow: ellipsis;"),
        "a label longer than its column ends in an ellipsis",
    ),
    (
        "",
        ".chart-track",
        Want::Has("height: var(--chart-bar-h);"),
        "every bar is one height",
    ),
    (
        "",
        ".fulfillment-track",
        Want::Has("position: relative;"),
        "a fulfillment track holds its notch",
    ),
];

#[test]
fn the_sheet_sets_a_row_once() {
    sheet_rows::check("magic.css", components::MAGIC_CSS, ROWS);
    let sheets = [
        components::MAGIC_CSS,
        components::SCREENS_CSS,
        components::DECK_PAGE_CSS,
    ]
    .concat();
    for variable in ROW_VARIABLES {
        assert_eq!(
            sheets.matches(variable).count(),
            1,
            "`{variable}` is set once, for every chart"
        );
    }
}

#[test]
fn no_host_forces_a_label_or_count_width() {
    let mut sheets = vec![
        ("magic.css".to_owned(), components::MAGIC_CSS.to_owned()),
        ("screens".to_owned(), components::SCREENS_CSS.to_owned()),
        (
            "deck_page.css".to_owned(),
            components::DECK_PAGE_CSS.to_owned(),
        ),
    ];
    for path in HOST_SHEETS {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
        let css = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        sheets.push((path.to_owned(), css));
    }
    for (sheet, css) in &sheets {
        for width in HOST_WIDTHS {
            assert!(
                !css.contains(width),
                "{sheet} sets `{width}`: a chart's label column is as wide as its own widest label"
            );
        }
    }
}

/// Every horizontal chart this crate exports, drawn once.
fn charts() -> String {
    let mut dom = VirtualDom::new(|| {
        rsx! {
            BarChart { bars: vec![Bar::new("creature", 30, 100)], orientation: BarOrientation::Horizontal }
            BarChart {
                bars: (0..8).map(|n| Bar::new(format!("type {n}"), 3, 40)).collect::<Vec<_>>(),
                orientation: BarOrientation::Horizontal,
                count_suffix: "%",
                fold: true,
            }
            BarChart {
                bars: vec![Bar::new("ramp", 10, 100)],
                orientation: BarOrientation::Horizontal,
                on_bar: Callback::new(|_: String| {}),
            }
            DrawOdds { deck_size: 99, buckets: vec![("Land", 36)] }
            DrawOdds {
                deck_size: 99,
                buckets: vec![("Land", 36), ("Ramp", 10)],
                role_tags: std::collections::BTreeMap::new(),
            }
            ColorBars { bars: vec![ColorBar { color: Some(Color::Green), count: 12, pct: 100 }] }
            ColorBarsGhost {}
            ManaFulfillment {
                rows: vec![ManaBalanceRow {
                    color: Color::Green,
                    sources_pct: 92,
                    spells_pct: 97,
                    fill_pct: 92,
                    keeps_up: true,
                }],
            }
        }
    });
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

/// The opening tags in `html` whose class names one of [`ROW_PARTS`].
fn row_part_tags(html: &str) -> Vec<&str> {
    html.split('<')
        .filter_map(|rest| rest.split_once('>').map(|(tag, _)| tag))
        .filter(|tag| {
            tag.split_once("class=\"")
                .and_then(|(_, rest)| rest.split_once('"'))
                .is_some_and(|(classes, _)| {
                    classes
                        .split_whitespace()
                        .any(|class| ROW_PARTS.contains(&class))
                })
        })
        .collect()
}

#[test]
fn no_chart_styles_its_own_rows() {
    let html = charts();
    let tags = row_part_tags(&html);
    for part in ROW_PARTS {
        assert!(
            tags.iter().any(|tag| tag.contains(part)),
            "no `{part}` drawn: {html}"
        );
    }
    for tag in tags {
        let Some((_, rest)) = tag.split_once("style=\"") else {
            continue;
        };
        let style = rest.split_once('"').map_or(rest, |(style, _)| style);
        for declaration in style.split(';').filter(|d| !d.trim().is_empty()) {
            let property = declaration.split(':').next().unwrap_or_default().trim();
            assert!(
                INLINE_ALLOWED.contains(&property),
                "a row part sets `{property}` inline; the sheet sets a row once: <{tag}>"
            );
        }
    }
}

#[test]
fn every_bar_sits_in_a_row_of_its_chart_s_grid() {
    let html = charts();
    let tracks = html.matches("chart-track").count();
    let rows =
        html.matches(r#"class="chart-row""#).count() + html.matches(r#"class="chart-row "#).count();
    assert_eq!(tracks, rows, "a bar outside a `chart-row`: {html}");
    assert!(
        html.contains("Green: 92% of sources, 97% of colored pips"),
        "no fulfillment row label: {html}"
    );
}
