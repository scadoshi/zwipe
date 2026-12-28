//! Deck charts, shared by the app's Cards section and
//! the web's deck page, the owner's and a shared deck's.
//!
//! Pure div-bar charts (no canvas, no JS) styled against the theme variables,
//! fed the chart-ready tuples `DeckMetrics` produces (`mana_curve_bars`,
//! `oracle_tag_bars`). Shared so both surfaces render the same picture. A horizontal chart with more than
//! [`FOLD_AT`] rows shows that many and folds the rest behind a [`SeeMore`]
//! chip.

use dioxus::prelude::*;
use orangui_core::number;
use zwipe_core::domain::card::oracle_tag;
/// One bar of a [`BarChart`], zwipe-ui's chart bar, so a client hands the
/// bars zwipe-ui computes straight to the chart.
pub use zwipe_ui::activity::Bar;
use zwipe_ui::tone::Tone;

use crate::fold::{FOLD_AT, Fold, SeeMore, fold_split};
use crate::kept::{KeptChips, use_kept_if};
use crate::role_tags::OtagDef;

/// A chart's title, a sentence-case h3 centered over each flattened chart
/// block, one level under the fold or section heading that holds the chart.
///
/// `hint` is whatever the host wants right of the title, in practice the app's
/// "?" button, beside the heading rather than inside it. It is an `Element`
/// rather than a topic because the hint system lives in the app and this
/// crate is shared with the site, which has none.
///
/// `aside` is the chart's one average, small and muted at the row's right end.
#[component]
pub fn ChartLabel(
    text: &'static str,
    hint: Option<Element>,
    #[props(default)] aside: Option<String>,
) -> Element {
    let class = if aside.is_some() {
        "chart-label chart-label-wide"
    } else {
        "chart-label"
    };
    rsx! {
        div { class,
            h3 { class: "chart-title", "{text}" }
            if let Some(h) = hint { {h} }
            if let Some(aside) = aside {
                span { class: "chart-aside", "{aside}" }
            }
        }
    }
}

/// Which way a [`BarChart`] lays its bars.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BarOrientation {
    /// Columns in a row, counts above, labels in a row beneath.
    #[default]
    Vertical,
    /// One row per bar: label, bar, count.
    Horizontal,
}

/// How a [`BarChart`] cases its labels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LabelCase {
    /// Sentence case, every chart's look.
    #[default]
    Sentence,
    /// As given, for labels whose casing is already theirs.
    AsIs,
}

/// `label` as a chart shows it under `case`.
fn shown_label(label: &str, case: LabelCase) -> String {
    match case {
        LabelCase::Sentence => zwipe_core::text::sentence_case(label),
        LabelCase::AsIs => label.to_owned(),
    }
}

/// The fewest columns a vertical chart lays out: a chart with fewer bars
/// draws them at this many columns' width, centered, so one bar reads as a
/// bar and not a slab.
const VERTICAL_MIN_SLOTS: usize = 4;

/// How a [`BarChart`] lays its bars and labels out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
    Vertical,
    /// Horizontal rows with plain text labels.
    Rows,
    /// Horizontal rows with tappable chip labels and a reveal under the open
    /// row.
    ChipRows,
}

impl Layout {
    fn new(orientation: BarOrientation, tappable: bool) -> Self {
        match (orientation, tappable) {
            (BarOrientation::Vertical, _) => Self::Vertical,
            (BarOrientation::Horizontal, false) => Self::Rows,
            (BarOrientation::Horizontal, true) => Self::ChipRows,
        }
    }
}

/// Where a chip chart's reveal sits: under the row whose key is `key`, eased
/// open or shut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RevealAt<'k> {
    key: &'k str,
    open: bool,
}

/// The reveal follows `selected` and stays under the last opened row while
/// it closes, so its content is still there for the collapse to ease out.
fn reveal_at<'k>(selected: Option<&'k str>, shown: Option<&'k str>) -> Option<RevealAt<'k>> {
    match selected {
        Some(key) => Some(RevealAt { key, open: true }),
        None => shown.map(|key| RevealAt { key, open: false }),
    }
}

/// One count-based bar chart: an optional [`ChartLabel`] sub-heading, then
/// the bars with their counts and labels.
///
/// A horizontal chart is one `chart-rows` grid of `chart-row`s, the rows every
/// horizontal chart draws: its label column is as wide as its own widest label
/// and the classes set the row's height, bar, type and gaps.
///
/// With `on_bar` set, each label is tappable and reports its bar's key, and
/// the bar whose key is `selected` is the open one. A vertical chart tints
/// that label in the accent color. A horizontal chart draws each label as a
/// `.chip`, selected when open, and eases `reveal`'s content open directly
/// under the open row, one row at a time. A bar that is not
/// [`Bar::revealable`] draws a muted static chip there and reports no tap.
///
/// With `fold` set, a horizontal chart shows its first [`FOLD_AT`] rows and
/// folds the rest behind a [`SeeMore`] chip; the fold's state is this chart's
/// and starts shut. A vertical chart never folds.
#[component]
pub fn BarChart(
    /// The [`ChartLabel`] over the bars; none renders the bars alone.
    #[props(default)]
    label: Option<&'static str>,
    bars: Vec<Bar>,
    /// "?" beside the label.
    #[props(default)]
    hint: Option<Element>,
    #[props(default)] orientation: BarOrientation,
    #[props(default)] label_case: LabelCase,
    #[props(default)] on_bar: Option<Callback<String>>,
    #[props(default)] selected: Option<String>,
    /// Horizontal with `on_bar` only: the content under the open row, given
    /// that row's key. It is also called for the row just closed while the
    /// reveal eases shut.
    #[props(default)]
    reveal: Option<Callback<String, Element>>,
    /// Printed after every count, such as `%` for a chart of rates. Empty
    /// prints the bare count.
    #[props(default)]
    count_suffix: &'static str,
    /// Horizontal only: show [`FOLD_AT`] rows and fold the rest.
    #[props(default)]
    fold: bool,
) -> Element {
    let layout = Layout::new(orientation, on_bar.is_some());
    let fold_at = if fold { FOLD_AT } else { usize::MAX };
    let (shown_bars, folded_bars) = fold_split(&bars, fold_at);
    // Starts open when the selected row sits behind it, so a row kept for Back shows.
    let mut fold_open = use_signal(|| {
        selected.as_deref().is_some_and(|key| {
            folded_bars.is_some_and(|rest| rest.iter().any(|bar| bar.key == key))
        })
    });
    let toggle_fold = use_callback(move |()| fold_open.toggle());
    // The last opened key, kept through a close so the reveal can ease out.
    let mut shown: Signal<Option<String>> = use_signal(|| None);
    let shown_key = shown();
    let reveal_row = reveal_at(selected.as_deref(), shown_key.as_deref());
    // A vertical chart's column: an equal share of at least
    // `VERTICAL_MIN_SLOTS` columns, its 0.25rem gaps taken out first.
    let slots = bars.len().max(VERTICAL_MIN_SLOTS);
    let column = format!("flex:0 0 calc((100% - {slots} * 0.25rem + 0.25rem) / {slots});");
    // A vertical chart's label: a tappable one adds the pointer, and the
    // selected one the accent.
    let label_style = |bar: &Bar| {
        let base = format!(
            "{column}text-align:center;font-size:0.65rem;color:var(--text-primary);opacity:0.9;"
        );
        if on_bar.is_none() {
            return base;
        }
        let is_selected = selected.as_deref() == Some(bar.key.as_str());
        if is_selected {
            format!("{base}cursor:pointer;color:var(--accent-primary);opacity:1;")
        } else {
            format!("{base}cursor:pointer;")
        }
    };
    let tap = move |key: String| {
        move |evt: MouseEvent| {
            if let Some(cb) = on_bar {
                evt.stop_propagation();
                cb.call(key.clone());
            }
        }
    };
    let tap_chip = move |key: String| {
        move |evt: MouseEvent| {
            evt.stop_propagation();
            shown.set(Some(key.clone()));
            if let Some(cb) = on_bar {
                cb.call(key.clone());
            }
        }
    };
    let chip_label = |bar: &Bar| shown_label(&bar.label, label_case);
    let chip_class = |bar: &Bar| {
        if selected.as_deref() == Some(bar.key.as_str()) {
            "chip selected"
        } else {
            "chip"
        }
    };
    let reveal_at_bar = |bar: &Bar| reveal_row.filter(|at| at.key == bar.key);
    let reveal_class = |bar: &Bar| {
        if reveal_at_bar(bar).is_some_and(|at| at.open) {
            "keyword-reveal open"
        } else {
            "keyword-reveal"
        }
    };
    let reveal_content = |bar: &Bar| {
        reveal_at_bar(bar)?;
        reveal.map(|r| r.call(bar.key.clone()))
    };
    let plain_row = |index: usize, bar: &Bar| {
        let label = shown_label(&bar.label, label_case);
        rsx! {
            div { class: "chart-row",
                span { class: "chart-row-label", title: "{label}", "{label}" }
                div { class: "chart-track",
                    div { class: "chart-fill chart-bar", style: "width:{bar.pct}%;{bar_delay(index)}" }
                }
                span { class: "chart-row-count", "{number::with_separators(bar.count)}{count_suffix}" }
            }
        }
    };
    // The row and its reveal, spanning the grid.
    let chip_row = |index: usize, bar: &Bar| {
        rsx! {
            ChipBarRow {
                label: rsx! {
                    if bar.revealable {
                        button { class: chip_class(bar), title: chip_label(bar), onclick: tap_chip(bar.key.clone()),
                            "{chip_label(bar)}"
                        }
                    } else {
                        span { class: "stat-chip stat-chip-muted", title: chip_label(bar), "{chip_label(bar)}" }
                    }
                },
                pct: bar.pct,
                fill_class: "chart-fill chart-bar",
                fill_delay: bar_delay(index),
                count: format!("{}{count_suffix}", number::with_separators(bar.count)),
                reveal_class: reveal_class(bar),
                reveal: reveal_content(bar),
            }
        }
    };
    rsx! {
        div { class: "chart-block",
            if let Some(text) = label {
                ChartLabel { text, hint }
            }
            match layout {
                Layout::Vertical => rsx! {
                    div { style: "display:flex;justify-content:center;align-items:flex-end;gap:var(--space-1);height:6rem;",
                        for bar in bars.iter() {
                            div { style: "{column}display:flex;flex-direction:column;align-items:center;justify-content:flex-end;height:100%;gap:0.15rem;",
                                if bar.count > 0 {
                                    span {
                                        class: "chart-ride",
                                        style: format!("font-size:0.75rem;color:var(--text-primary);opacity:0.9;line-height:1;{}", ride_from(bar.pct)),
                                        "{number::with_separators(bar.count)}{count_suffix}"
                                    }
                                }
                                div {
                                    class: if bar.tone == Some(Tone::Pass) { "chart-bar chart-bar-up chart-bar-pass" } else { "chart-bar chart-bar-up" },
                                    style: format!("width:100%;height:{}%;{};border-radius:var(--bar-column-radius) var(--bar-column-radius) 0 0;", bar.pct, column_fill(bar.tone)),
                                }
                            }
                        }
                    }
                    div { style: "display:flex;justify-content:center;gap:var(--space-1);",
                        for bar in bars.iter() {
                            span { style: label_style(bar), onclick: tap(bar.key.clone()), {shown_label(&bar.label, label_case)} }
                        }
                    }
                },
                // One grid per chart, so its label column is as wide as its own
                // widest label on every row, the folded ones included. A fold
                // inside it shares its columns.
                Layout::Rows => rsx! {
                    div { class: "chart-rows",
                        for (index, bar) in shown_bars.iter().enumerate() {
                            {plain_row(index, bar)}
                        }
                        if let Some(rest) = folded_bars {
                            Fold { open: fold_open(), subgrid: true,
                                for (index, bar) in rest.iter().enumerate() {
                                    {plain_row(index, bar)}
                                }
                            }
                        }
                    }
                    if folded_bars.is_some() {
                        SeeMore { open: fold_open(), on_toggle: toggle_fold }
                    }
                },
                Layout::ChipRows => rsx! {
                    div { class: "chart-rows chart-chip-grid",
                        for (index, bar) in shown_bars.iter().enumerate() {
                            {chip_row(index, bar)}
                        }
                        if let Some(rest) = folded_bars {
                            Fold { open: fold_open(), subgrid: true,
                                for (index, bar) in rest.iter().enumerate() {
                                    {chip_row(index, bar)}
                                }
                            }
                        }
                    }
                    if folded_bars.is_some() {
                        SeeMore { open: fold_open(), on_toggle: toggle_fold }
                    }
                },
            }
        }
    }
}

/// One row of a chip chart's grid: the row (its label cell, the bar and the count) and the
/// row's reveal spanning the grid. The reveal is mounted shut under every row so opening one is
/// a class change the reveal can ease, not a fresh node.
#[component]
fn ChipBarRow(
    label: Element,
    pct: u32,
    fill_class: &'static str,
    fill_delay: String,
    count: String,
    reveal_class: &'static str,
    reveal: Option<Element>,
) -> Element {
    rsx! {
        div { class: "chart-row",
            div { class: "chart-chip-label", {label} }
            div { class: "chart-track",
                div { class: "{fill_class}", style: "width:{pct}%;{fill_delay}" }
            }
            span { class: "chart-row-count", "{count}" }
        }
        div { class: reveal_class,
            div { class: "keyword-reveal-inner",
                if let Some(content) = reveal {
                    {content}
                }
            }
        }
    }
}

/// A column's fill: its action color, or the text color dimmed, as a skip's gray.
///
/// The color is the `background-color` longhand, never the `background` shorthand. Dioxus
/// restyles a bar whose value changed by setting the new style and then putting back every old
/// longhand that reads empty, and the longhands of a shorthand holding a `var()` always read
/// empty, so putting them back wipes the color and the bar goes blank.
fn column_fill(tone: Option<Tone>) -> String {
    match tone {
        Some(tone @ (Tone::Add | Tone::Remove | Tone::SetAside | Tone::Skip | Tone::Undo)) => {
            format!("background-color:var(--color-{})", tone.attr())
        }
        // A pass column reads its fill and opacity through variables, so a theme that can't tell
        // it from the others by color (`chart-bar-pass` in magic.css) draws it hollow.
        Some(Tone::Pass) => {
            "background-color:var(--chart-pass-fill, var(--text-primary));opacity:var(--chart-pass-opacity, 0.65)".to_owned()
        }
        None => "background-color:var(--text-primary);opacity:0.65".to_owned(),
    }
}

/// The deck's Oracle tags by count, each name a chip whose tapped tag opens its [`OtagDef`] under
/// its row, the rows past the first [`FOLD_AT`] folded.
#[component]
pub fn DeckCharts(
    /// The deck's oracle tags by count (`DeckMetrics::oracle_tag_bars`).
    #[props(default)]
    oracle_tag_bars: Option<Vec<(String, usize, u32)>>,
    /// "?" beside the Oracle tags label.
    #[props(default)]
    oracle_tag_hint: Option<Element>,
    #[props(default)] describe_tag: Option<Callback<String, Option<String>>>,
    #[props(default)] on_examples: Option<Callback<String>>,
) -> Element {
    // A screen that provides [`KeptChips`] gets its open tag back on Back.
    let chips = try_use_context::<KeptChips>();
    let mut selected_tag: Signal<Option<String>> =
        use_kept_if(chips.map(|c| c.slot("charts tag")), || None);
    let tag_reveal = use_callback(move |slug: String| {
        rsx! {
            OtagDef { slug, describe_tag, on_examples }
        }
    });
    let toggle_tag = use_callback(move |key: String| {
        if selected_tag().as_deref() == Some(key.as_str()) {
            selected_tag.set(None);
        } else {
            selected_tag.set(Some(key));
        }
    });
    rsx! {
        if let Some(tag_bars) = oracle_tag_bars.as_ref() {
            if !tag_bars.is_empty() {
                BarChart {
                    label: "Oracle tags",
                    bars: named_tag_bars(tag_bars),
                    hint: oracle_tag_hint,
                    orientation: BarOrientation::Horizontal,
                    on_bar: toggle_tag,
                    selected: selected_tag(),
                    reveal: tag_reveal,
                    fold: true,
                }
            }
        }
    }
}

/// `DeckMetrics` oracle tag tuples as bars, each keyed by its slug and
/// labeled by its display name.
fn named_tag_bars(bars: &[(String, usize, u32)]) -> Vec<Bar> {
    bars.iter()
        .map(|(slug, count, pct)| Bar {
            label: oracle_tag::display_name(slug),
            ..Bar::new(
                slug.clone(),
                u64::try_from(*count).unwrap_or(u64::MAX),
                *pct,
            )
        })
        .collect()
}

/// How far each bar's entrance trails the one before it, in milliseconds:
/// the portfolio's fleet chart's row stagger, so the charts arrive alike.
const BAR_STAGGER_MS: usize = 45;

/// The last bar that trails the one before it; every bar after it starts
/// with it, so a long chart is in within about half a second.
const STAGGERED_BARS: usize = 8;

/// The inline `animation-delay` for the bar at `index`, which orangui's
/// `.chart-bar` entrance reads.
pub(crate) fn bar_delay(index: usize) -> String {
    format!(
        "animation-delay:{}ms;",
        index.min(STAGGERED_BARS).saturating_mul(BAR_STAGGER_MS)
    )
}

/// The inline start of a column's value as it rides its bar up: down by the
/// bar's drawn height, a `pct` share of the 6rem chart, capped at the room the
/// value and its gap leave a full column, which the `.chart-ride` entrance
/// eases to nothing on the bar's own clock. The columns start together, so
/// every value rides on one clock.
fn ride_from(pct: u32) -> String {
    format!("--ride-from:min(calc(6rem * {pct} / 100), calc(6rem - 1em - 0.15rem));")
}

/// Mana curve (nonland CMC histogram), rendered flat, with the nonland cards' `average` mana
/// value beside its heading.
#[component]
pub fn ManaCurve(
    mana_curve_bars: [(usize, u32); 7],
    average: f64,
    hint: Option<Element>,
) -> Element {
    rsx! {
        div { class: "chart-block",
            ChartLabel { text: "Mana curve", hint, aside: format!("{average:.1} average") }
            div { style: "display:flex;align-items:flex-end;gap:var(--space-1);height:6rem;",
                for (count, pct) in mana_curve_bars.iter() {
                    div { style: "flex:1;display:flex;flex-direction:column;align-items:center;justify-content:flex-end;height:100%;gap:0.15rem;",
                        if *count > 0 {
                            span {
                                class: "chart-ride",
                                style: format!("font-size:0.6rem;color:var(--text-primary);opacity:0.9;line-height:1;{}", ride_from(*pct)),
                                "{count}"
                            }
                        }
                        div {
                            class: "chart-bar chart-bar-up",
                            style: format!("width:100%;height:{pct}%;{};border-radius:var(--bar-column-radius) var(--bar-column-radius) 0 0;", column_fill(None)),
                        }
                    }
                }
            }
            div { style: "display:flex;gap:var(--space-1);",
                for label in ["0", "1", "2", "3", "4", "5", "6+"] {
                    span { style: "flex:1;text-align:center;font-size:0.65rem;color:var(--text-primary);opacity:0.9;", "{label}" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_fills_in_its_action_color_and_a_skip_stays_gray() {
        for (tone, color) in [
            (Tone::Add, "success"),
            (Tone::SetAside, "maybe"),
            (Tone::Remove, "error"),
        ] {
            assert_eq!(
                column_fill(Some(tone)),
                format!("background-color:var(--color-{color})")
            );
        }
        assert_eq!(
            column_fill(None),
            "background-color:var(--text-primary);opacity:0.65"
        );
        assert_eq!(
            column_fill(Some(Tone::Pass)),
            "background-color:var(--chart-pass-fill, var(--text-primary));opacity:var(--chart-pass-opacity, 0.65)",
            "a skip is the same gray unless its theme draws it hollow"
        );
    }

    #[test]
    fn reveal_follows_the_selected_row() {
        assert_eq!(
            reveal_at(Some("ramp"), Some("removal")),
            Some(RevealAt {
                key: "ramp",
                open: true
            }),
            "a selection moves the reveal off the last shown row"
        );
    }

    #[test]
    fn reveal_stays_under_the_closed_row_while_shut() {
        assert_eq!(
            reveal_at(None, Some("ramp")),
            Some(RevealAt {
                key: "ramp",
                open: false
            })
        );
        assert_eq!(reveal_at(None, None), None, "nothing opened yet");
    }

    #[test]
    fn only_a_horizontal_tappable_chart_draws_chips() {
        assert_eq!(
            Layout::new(BarOrientation::Horizontal, true),
            Layout::ChipRows
        );
        assert_eq!(Layout::new(BarOrientation::Horizontal, false), Layout::Rows);
        assert_eq!(
            Layout::new(BarOrientation::Vertical, true),
            Layout::Vertical
        );
        assert_eq!(
            Layout::new(BarOrientation::Vertical, false),
            Layout::Vertical
        );
    }
}
