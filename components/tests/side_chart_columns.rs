//! In the deck page's side column every horizontal chart shares one label column and one count
//! column: from the side column's breakpoint `.deck-side` sets `--chart-label-w` and
//! `--chart-count-w`, and every chart's label and count cells read them through their classes,
//! falling back to the chart's own widths everywhere else.

#[path = "support/sheet_rows.rs"]
mod sheet_rows;

use components::{Bar, BarChart, BarOrientation, DrawOdds, ManaFulfillment};
use dioxus::prelude::*;
use sheet_rows::{Row, Want};
use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_core::domain::deck::deck_metrics::ManaBalanceRow;

/// The block that stands the side column beside the cards.
const SIDE_COLUMN: &str = "@media (min-width: 75rem) {";

const ROWS: &[Row] = &[
    (
        SIDE_COLUMN,
        ".deck-side",
        Want::Has("--chart-label-w: 7.5rem;"),
        "the side column's charts share one label column",
    ),
    (
        SIDE_COLUMN,
        ".deck-side",
        Want::Has("--chart-count-w: 3.5rem;"),
        "the side column's charts share one count column",
    ),
    (
        "",
        ".chart-row-label",
        Want::Has("width: var(--chart-label-w, var(--chart-own-label-w));"),
        "a word label takes the shared width, or its own chart's outside the side column",
    ),
    (
        "",
        ".chart-row-label",
        Want::Lacks("!important"),
        "the shared width wins through the cascade, so the chart keeps its own outside the side column",
    ),
    (
        "",
        ".chart-row-count",
        Want::Has("width: var(--chart-count-w, var(--chart-own-count-w));"),
        "a count takes the shared width, or its own chart's outside the side column",
    ),
    (
        "",
        ".chart-chip-grid",
        Want::Has(
            "grid-template-columns: var(--chart-label-w, fit-content(50%)) minmax(0, 1fr) var(--chart-count-w, auto);",
        ),
        "a chip chart takes the shared columns, or sizes to its chips and counts outside the side column",
    ),
    (
        SIDE_COLUMN,
        ".deck-side .color-bar-row",
        Want::Has(
            "grid-template-columns: var(--chart-label-w) minmax(0, 1fr) var(--chart-count-w);",
        ),
        "a color row's pip and count sit in the shared columns",
    ),
    (
        SIDE_COLUMN,
        ".deck-side .color-bar-row.fulfillment-row",
        Want::Has("calc(var(--chart-count-w) - 1rem - var(--space-2))"),
        "a fulfillment row's check and share together fill the shared count column",
    ),
    (
        "",
        ".fulfillment-track",
        Want::Has("position: relative;"),
        "a fulfillment track holds its notch",
    ),
];

#[test]
fn the_side_column_sets_the_shared_widths_and_the_cells_read_them() {
    sheet_rows::check("magic.css", components::MAGIC_CSS, ROWS);
}

#[test]
fn every_horizontal_chart_cell_carries_its_width_class() {
    let mut dom = VirtualDom::new(|| {
        rsx! {
            BarChart { bars: vec![Bar::new("creature", 30, 100)], orientation: BarOrientation::Horizontal }
            BarChart {
                bars: vec![Bar::new("ramp", 10, 100)],
                orientation: BarOrientation::Horizontal,
                on_bar: Callback::new(|_: String| {}),
            }
            DrawOdds { deck_size: 99, buckets: vec![("Land", 36)] }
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
    let html = dioxus_ssr::render(&dom);
    for class in [
        "chart-row-label",
        "chart-row-count",
        "chart-chip-grid",
        "chart-chip-label",
        "fulfillment-row",
        "fulfillment-check",
        "fulfillment-count",
        "fulfillment-track",
        "fulfillment-notch",
    ] {
        assert!(html.contains(class), "no `{class}` cell: {html}");
    }
    assert!(
        html.contains("Green: 92% of sources, 97% of colored pips"),
        "no row label: {html}"
    );
    for inline in [
        "width:5ch",
        "width:12ch",
        "width:3ch",
        "width:4ch",
        "width:1.25rem",
        "width:6ch",
        "fit-content",
    ] {
        assert!(
            !html.contains(inline),
            "an inline `{inline}` would override the shared width: {html}"
        );
    }
}

/// A phone's deck Profile, on the web and in the app.
const PHONE_ROWS: &[Row] = &[
    (
        "",
        ":is(.deck-page-split, .deck-profile-column)",
        Want::Has("--chart-count-w: 3.5rem;"),
        "a phone's charts share one count column, so their bars end together",
    ),
    (
        "",
        ":is(.deck-page-split, .deck-profile-column)",
        Want::Has("--color-bar-count-width: var(--chart-count-w);"),
        "a color row's count takes the shared column",
    ),
    (
        "",
        ":is(.deck-page-split, .deck-profile-column) .fulfillment-count",
        Want::Has("calc(var(--chart-count-w) - 1rem - var(--space-2))"),
        "a fulfillment row's check and share together fill the count column",
    ),
    (
        "",
        ".chart-label",
        Want::Has("align-self: flex-start;"),
        "a chart's heading starts at its chart's left edge",
    ),
    (
        "",
        ".color-chart",
        Want::Has("padding: 0 var(--space-4);"),
        "a chart starts on the edge of the rows over it",
    ),
];

#[test]
fn a_phone_s_bars_end_together_under_headings_at_the_left() {
    sheet_rows::check("magic.css", include_str!("../assets/magic.css"), PHONE_ROWS);
}
