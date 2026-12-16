//! The card page's stats widgets are regular tables in the shared data table style: a header row
//! of plain column names in the muted ink, then a row of cells per stat under a thin rule, the
//! numbers right-aligned as plain text, compact enough that every panel fits a wide window.

use std::collections::HashSet;

use components::CardStatsWidget;
use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;
use zwipe_ui::screens::card_lookup::stats::{Cell, Row, Widget};

fn render(app: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    dom.render_immediate(&mut NoOpMutations);
    dioxus_ssr::render(&dom)
}

fn widget(cells: Vec<Cell>) -> Widget {
    Widget {
        title: "Swipes",
        heads: &["Stat", "Count", "Rate"],
        rows: vec![Row {
            label: "Add",
            cells,
        }],
        empty: None,
    }
}

#[test]
fn a_real_table_with_a_header_row_and_a_row_of_cells_per_stat() {
    let html = render(|| {
        let folded = use_signal(HashSet::new);
        rsx! {
            CardStatsWidget {
                widget: widget(vec![Cell::Figure("312".to_owned()), Cell::Figure("25%".to_owned())]),
                folded,
            }
        }
    });
    assert!(html.contains(r#"<table class="data-table">"#), "{html}");
    assert!(
        html.contains(r#"<thead><tr><th scope="col">Stat</th><th scope="col" class="data-table-num">Count</th><th scope="col" class="data-table-num">Rate</th></tr></thead>"#),
        "plain column names: {html}"
    );
    assert!(
        html.contains(r#"<tbody><tr><th scope="row">Add</th><td class="data-table-num">312</td><td class="data-table-num">25%</td></tr></tbody>"#),
        "a row of cells: {html}"
    );
    for colored in ["stat-chip", "tag-table", "palette"] {
        assert!(!html.contains(colored), "no {colored}: {html}");
    }
}

#[test]
fn while_the_stats_load_the_table_is_all_ghost_with_the_same_rows_and_columns() {
    let html = render(|| {
        let folded = use_signal(HashSet::new);
        rsx! {
            CardStatsWidget { widget: widget(vec![Cell::Loading, Cell::Loading]), folded }
        }
    });
    assert!(
        html.contains(r#"<span class="skeleton-bar ghost-text" style="width: 6ch;"></span>"#),
        "the panel's title ghosts at its length: {html}"
    );
    for text in [">Stat<", ">Count<", ">Rate<", ">Add<", ">Swipes<", "…"] {
        assert!(
            !html.contains(text),
            "no real text in the skeleton, {text}: {html}"
        );
    }
    assert!(!html.contains("chip"), "no chip ghosts: {html}");
    assert!(
        html.contains(r#"<thead><tr><th scope="col"><span class="skeleton-bar data-table-ghost" style="width: 4ch;"></span></th>"#),
        "the header row ghosts each name at its length: {html}"
    );
    assert!(
        html.contains(r#"<tbody><tr><th scope="row"><span class="skeleton-bar data-table-ghost" style="width: 3ch;"></span></th><td class="data-table-num"><span class="skeleton-bar data-table-ghost" style="width: 3ch;"></span></td>"#),
        "each row ghosts its label and every number cell: {html}"
    );
    assert_eq!(
        html.matches("skeleton-bar data-table-ghost").count(),
        6,
        "3 heads, a label, 2 figures: {html}"
    );
}
