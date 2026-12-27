//! A data table whose rows are named by chips: Playstyle's Card roles and Oracle tags tables and
//! Activity's. The first column names each row with a chip, the columns after it hold bars, and a
//! tap on a chip eases something open under its row. Its columns come from the panel's width, the
//! `.tag-data-table` rules in `magic.css`, so every such table lines up with the others. The table
//! also carries its longest name's length as `--name-chars`, for a host that sizes the name
//! column to the names instead.

use std::collections::HashSet;

use dioxus::prelude::*;

use crate::GhostText;
use crate::cut_text::CutText;

/// One row of a [`ChipTable`].
#[derive(Debug, Clone, PartialEq)]
pub struct ChipTableRow {
    /// The row's identity, what a tap on its chip hands to the table's reveal.
    pub key: String,
    /// What the row's chip reads.
    pub label: String,
    /// Whether a tap opens something under the row; a row that opens nothing draws a muted chip
    /// that takes no tap.
    pub revealable: bool,
    /// The row's bar cells, one per bar column, `None` an empty cell.
    pub cells: Vec<Option<Element>>,
}

/// A table with a column named `name` of chips, then a bar column per name in `columns`. `class`
/// joins the table's classes. Tapping a chip eases `reveal`'s content for its row open under it,
/// one row at a time; tapping the open chip closes it. With `names_cut` a chip too narrow for its
/// name ends it in an ellipsis, and what the chip opens starts with the name in full; a name that
/// fits is not said twice.
#[component]
pub fn ChipTable(
    name: &'static str,
    columns: Vec<&'static str>,
    #[props(default)] class: &'static str,
    #[props(default)] names_cut: bool,
    rows: Vec<ChipTableRow>,
    reveal: Callback<String, Element>,
) -> Element {
    // The rows whose drawn name is cut, by key.
    let mut cut_keys: Signal<HashSet<String>> = use_signal(HashSet::new);
    let mut open_key: Signal<Option<String>> = use_signal(|| None);
    // The last opened row, kept through a close so what it revealed eases out.
    let mut shown_key: Signal<Option<String>> = use_signal(|| None);
    let open = open_key();
    let shown = shown_key();
    let is_open = |key: &str| open.as_deref() == Some(key);
    let span = columns.len().saturating_add(1);
    let name_chars = name_chars(name, rows.iter().map(|row| ghost_width(&row.label)));
    let tap = move |key: String| {
        move |evt: MouseEvent| {
            evt.stop_propagation();
            if open_key().as_deref() == Some(key.as_str()) {
                open_key.set(None);
            } else {
                open_key.set(Some(key.clone()));
                shown_key.set(Some(key.clone()));
            }
        }
    };
    rsx! {
        table { class: table_class(class), style: "--name-chars: {name_chars};",
            thead {
                tr {
                    th { scope: "col", {name} }
                    for column in columns {
                        th { key: "{column}", scope: "col", class: "data-table-bar", {column} }
                    }
                }
            }
            tbody {
                for row in rows {
                    Fragment { key: "{row.key}",
                        tr {
                            th { scope: "row",
                                if row.revealable {
                                    button {
                                        class: if is_open(&row.key) { "chip selected" } else { "chip" },
                                        // The full name, which a long one's ellipsis cuts.
                                        title: "{row.label}",
                                        onclick: tap(row.key.clone()),
                                        if names_cut {
                                            CutText {
                                                text: row.label.clone(),
                                                oncut: {
                                                    let key = row.key.clone();
                                                    move |is_cut| {
                                                        if is_cut {
                                                            cut_keys.write().insert(key.clone());
                                                        } else {
                                                            cut_keys.write().remove(&key);
                                                        }
                                                    }
                                                },
                                            }
                                        } else {
                                            "{row.label}"
                                        }
                                    }
                                } else {
                                    span { class: "stat-chip stat-chip-muted", title: "{row.label}", "{row.label}" }
                                }
                            }
                            for (i , cell) in row.cells.into_iter().enumerate() {
                                td { key: "{i}", class: "data-table-bar",
                                    if let Some(cell) = cell {
                                        {cell}
                                    }
                                }
                            }
                        }
                        // Mounted shut under every row so opening one is a class change the
                        // reveal can ease, not a fresh node.
                        tr { class: "data-table-detail",
                            td { colspan: "{span}",
                                div { class: if is_open(&row.key) { "keyword-reveal open" } else { "keyword-reveal" },
                                    div { class: "keyword-reveal-inner",
                                        if shown.as_deref() == Some(row.key.as_str()) {
                                            if cut_keys.read().contains(&row.key) {
                                                p { class: "chip-full-name", "{row.label}" }
                                            }
                                            {reveal.call(row.key.clone())}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// One row of a [`ChipTableGhost`]: a name `chars` characters wide, then its bar cells' ghosts.
#[derive(Debug, Clone, PartialEq)]
pub struct ChipTableGhostRow {
    /// How wide the row's name draws, in characters.
    pub chars: u16,
    /// The row's bar ghosts, one per bar column.
    pub cells: Vec<Element>,
}

/// A [`ChipTable`], all ghost: the first column's `name` and each of `columns`' names as bars as
/// wide as the words, then `rows`, each a chip's box as wide as its name, as tall as a loaded row. `class` joins the table's
/// classes, as the loaded table's does.
#[component]
pub fn ChipTableGhost(
    name: &'static str,
    columns: Vec<&'static str>,
    #[props(default)] class: &'static str,
    rows: Vec<ChipTableGhostRow>,
) -> Element {
    let name_chars = name_chars(name, rows.iter().map(|row| row.chars));
    rsx! {
        table { class: table_class(class), style: "--name-chars: {name_chars};",
            thead {
                tr {
                    th { scope: "col", {table_ghost(ghost_width(name))} }
                    for column in columns {
                        th { key: "{column}", scope: "col", class: "data-table-bar", {table_ghost(ghost_width(column))} }
                    }
                }
            }
            tbody {
                for (i , row) in rows.into_iter().enumerate() {
                    tr { key: "{i}",
                        // The loaded name is a chip, so its ghost is the chip's own box.
                        th { scope: "row", class: "data-table-ghost-label",
                            span { class: "chip ghost-box", GhostText { chars: row.chars } }
                        }
                        for (j , cell) in row.cells.into_iter().enumerate() {
                            td { key: "{j}", class: "data-table-bar", {cell} }
                        }
                    }
                }
            }
        }
    }
}

/// The table's classes: the data table's and the fixed chip-table columns', then `extra` when
/// given.
fn table_class(extra: &str) -> String {
    if extra.is_empty() {
        "data-table tag-data-table".to_owned()
    } else {
        format!("data-table tag-data-table {extra}")
    }
}

/// The widest thing in the name column in characters: the longest of `labels`, the rows' names,
/// or the column's own `name` when every row's is shorter.
fn name_chars(name: &str, labels: impl Iterator<Item = u16>) -> u16 {
    labels.fold(ghost_width(name), u16::max)
}

/// How many characters wide `words` draw, for a ghost bar standing in for them.
#[must_use]
pub(crate) fn ghost_width(words: &str) -> u16 {
    u16::try_from(words.chars().count()).unwrap_or(u16::MAX)
}

/// A data table cell's ghost, `chars` characters wide.
fn table_ghost(chars: u16) -> Element {
    rsx! {
        span { class: "skeleton-bar data-table-ghost", style: "width: {chars}ch;" }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(key: &str, revealable: bool) -> ChipTableRow {
        ChipTableRow {
            key: key.to_owned(),
            label: key.to_uppercase(),
            revealable,
            cells: vec![Some(rsx! { span { class: "cell", "1" } }), None],
        }
    }

    #[test]
    fn a_row_is_a_chip_then_a_cell_per_column_over_a_shut_detail_row() {
        let html = crate::test_render::render(move || {
            rsx! {
                ChipTable {
                    name: "Name",
                    columns: vec!["One", "Two"],
                    class: "extra",
                    rows: vec![row("a", true), row("b", false)],
                    reveal: |_| rsx! {},
                }
            }
        });
        assert!(
            html.contains(r#"class="data-table tag-data-table extra""#),
            "{html}"
        );
        assert!(
            html.contains("--name-chars: 4;"),
            "the column's name: {html}"
        );
        assert_eq!(
            html.matches(r#"<td class="data-table-bar""#).count(),
            4,
            "{html}"
        );
        assert_eq!(html.matches(r#"class="cell""#).count(), 2, "{html}");
        assert_eq!(html.matches(r#"colspan="3""#).count(), 2, "{html}");
        assert!(
            html.contains(r#"class="chip" title="A">A</button>"#),
            "{html}"
        );
        assert!(
            html.contains(r#"<span class="stat-chip stat-chip-muted" title="B">B</span>"#),
            "{html}"
        );
        assert!(!html.contains("keyword-reveal open"), "{html}");
    }

    #[test]
    fn a_table_that_cuts_names_keeps_the_whole_name_in_the_button() {
        let html = crate::test_render::render(move || {
            rsx! {
                ChipTable {
                    name: "Name",
                    columns: vec!["One", "Two"],
                    names_cut: true,
                    rows: vec![row("a", true)],
                    reveal: |_| rsx! {},
                }
            }
        });
        assert!(
            html.contains(r#"title="A"><span class="cut-text">A</span></button>"#),
            "{html}"
        );
        assert!(
            !html.contains("chip-full-name"),
            "nothing is measured as cut, so no name is said twice: {html}"
        );
    }

    #[test]
    fn a_ghost_table_draws_no_words_and_a_row_per_entry() {
        let rows = vec![
            ChipTableGhostRow {
                chars: 4,
                cells: vec![rsx! { span { class: "cell" } }],
            };
            3
        ];
        let html = crate::test_render::render(move || {
            rsx! {
                ChipTableGhost { name: "Name", columns: vec!["One"], rows }
            }
        });
        assert_eq!(html.matches("data-table-ghost-label").count(), 3, "{html}");
        assert!(!html.contains("Name") && !html.contains("One"), "{html}");
        assert!(
            html.contains(r#"class="data-table tag-data-table""#),
            "{html}"
        );
    }
}
