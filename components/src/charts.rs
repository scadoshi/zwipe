//! Deck distribution charts, shared by the app's Distributions section and
//! the web's deck page, the owner's and a shared deck's.
//!
//! Pure div-bar charts (no canvas, no JS) styled against the theme variables,
//! fed the chart-ready tuples `DeckMetrics` produces (`mana_curve_bars`,
//! `type_bars`, `card_role_bars`, `oracle_tag_bars`) and the color bars
//! zwipe-ui builds from it. Shared so both surfaces render the same picture. A horizontal chart with more than
//! [`FOLD_AT`] rows shows that many and folds the rest behind a [`SeeMore`]
//! chip.

use std::collections::BTreeMap;

use dioxus::prelude::*;
use orangui_core::number;
use zwipe_core::domain::card::{card_role, oracle_tag};
use zwipe_core::domain::deck::deck_metrics::ManaBalanceRow;
use zwipe_core::domain::deck::draw_odds;
/// One bar of a [`BarChart`], zwipe-ui's chart bar, so a client hands the
/// bars zwipe-ui computes straight to the chart.
pub use zwipe_ui::activity::Bar;
use zwipe_ui::colors::Bar as ColorBar;
use zwipe_ui::tone::Tone;

use crate::color_bars::{ColorBars, mana_var};
use crate::icons::{CHECK, DockIcon};
use crate::fold::{FOLD_AT, Fold, SeeMore, fold_split};
use crate::kept::{KeptChips, use_kept_if};
use crate::role_tags::{OtagDef, RoleTags};
use crate::step_glyph::{StepGlyph, StepSign};

/// A chart's title, a sentence-case h3 centered over each flattened chart
/// block, one level under the fold or section heading that holds the chart.
///
/// `hint` is whatever the host wants right of the title, in practice the app's
/// "?" button, beside the heading rather than inside it. It is an `Element`
/// rather than a topic because the hint system lives in the app and this
/// crate is shared with the site, which has none.
#[component]
pub fn ChartLabel(text: &'static str, hint: Option<Element>) -> Element {
    rsx! {
        div { class: "chart-label",
            h3 { class: "chart-title", "{text}" }
            if let Some(h) = hint { {h} }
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

/// Width of a horizontal chart's label column unless the host sets one.
const DEFAULT_LABEL_WIDTH: &str = "5ch";

/// Width of the Draw odds label column: the longest one-word role name,
/// Counterspell, on one line; a two-word role wraps.
const DRAW_ODDS_LABEL_WIDTH: &str = "12ch";

/// The Draw odds bucket that is the deck's lands, not a card role.
const LAND_BUCKET: &str = "Land";

/// A Draw odds count cell: a percent, a character wider than a bare count.
const ODDS_COUNT_STYLE: &str = SUFFIXED_COUNT_CELL_STYLE;

/// The fewest columns a vertical chart lays out: a chart with fewer bars
/// draws them at this many columns' width, centered, so one bar reads as a
/// bar and not a slab.
const VERTICAL_MIN_SLOTS: usize = 4;

/// A horizontal row's count cell. Its `chart-row-count` class sets the width,
/// a host's `--chart-count-w` or else the `--chart-own-count-w` given here.
const COUNT_CELL_STYLE: &str = "font-size:0.7rem;color:var(--text-primary);opacity:0.9;--chart-own-count-w:3ch;text-align:var(--chart-count-align,right);flex-shrink:0;";

/// [`COUNT_CELL_STYLE`] a character wider, for a count with a suffix.
const SUFFIXED_COUNT_CELL_STYLE: &str = "font-size:0.7rem;color:var(--text-primary);opacity:0.9;--chart-own-count-w:4ch;text-align:var(--chart-count-align,right);flex-shrink:0;";

/// How a [`BarChart`] lays its bars and labels out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
    Vertical,
    /// Horizontal rows with plain text labels in a fixed-width column.
    Rows,
    /// Horizontal rows with tappable chip labels in a column as wide as the
    /// widest chip, and a reveal under the open row.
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
    /// Horizontal only: the label column's CSS width. A chip column sizes to
    /// its widest chip instead. A host's `--chart-label-w` overrides both.
    #[props(default = DEFAULT_LABEL_WIDTH)]
    label_width: &'static str,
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
    let count_style = if count_suffix.is_empty() {
        COUNT_CELL_STYLE
    } else {
        SUFFIXED_COUNT_CELL_STYLE
    };
    // The last opened key, kept through a close so the reveal can ease out.
    let mut shown: Signal<Option<String>> = use_signal(|| None);
    let shown_key = shown();
    let reveal_row = reveal_at(selected.as_deref(), shown_key.as_deref());
    // A vertical chart's column: an equal share of at least
    // `VERTICAL_MIN_SLOTS` columns, its 0.25rem gaps taken out first.
    let slots = bars.len().max(VERTICAL_MIN_SLOTS);
    let column = format!("flex:0 0 calc((100% - {slots} * 0.25rem + 0.25rem) / {slots});");
    // The label's base style is the deck charts' exact string; a tappable
    // label adds the pointer, and the selected one the accent, after it. A
    // horizontal label's `chart-row-label` class sets its width, a host's
    // `--chart-label-w` or else `label_width`.
    let horizontal_label = format!(
        "--chart-own-label-w:{label_width};font-size:0.7rem;color:var(--text-primary);opacity:0.9;text-align:right;flex-shrink:0;"
    );
    let label_style = |bar: &Bar| {
        let base = match orientation {
            BarOrientation::Vertical => format!(
                "{column}text-align:center;font-size:0.65rem;color:var(--text-primary);opacity:0.9;"
            ),
            BarOrientation::Horizontal => horizontal_label.clone(),
        };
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
    // Rows space by their own padding, not the column's gap, so a shut fold
    // adds no height.
    let plain_row = |index: usize, bar: &Bar| {
        rsx! {
            div { style: "display:flex;align-items:center;gap:var(--space-2);padding:var(--space-1) 0;",
                span {
                    class: "chart-row-label",
                    style: label_style(bar),
                    onclick: tap(bar.key.clone()),
                    {shown_label(&bar.label, label_case)}
                }
                div { class: "chart-track",
                    div { class: "chart-fill chart-bar", style: "width:{bar.pct}%;{bar_delay(index)}" }
                }
                span { class: "chart-row-count", style: count_style, "{number::with_separators(bar.count)}{count_suffix}" }
            }
        }
    };
    // Three grid cells and the row's reveal, spanning the grid.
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
                count_style,
                reveal_class: reveal_class(bar),
                reveal: reveal_content(bar),
            }
        }
    };
    rsx! {
        div { style: "display:flex;flex-direction:column;gap:var(--space-1);padding:0 var(--space-3);",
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
                Layout::Rows => rsx! {
                    for (index, bar) in shown_bars.iter().enumerate() {
                        {plain_row(index, bar)}
                    }
                    if let Some(rest) = folded_bars {
                        Fold { open: fold_open(),
                            for (index, bar) in rest.iter().enumerate() {
                                {plain_row(index, bar)}
                            }
                        }
                        SeeMore { open: fold_open(), on_toggle: toggle_fold }
                    }
                },
                // A grid rather than flex rows so the chip column is as wide as
                // the widest chip on every row; `chart-chip-grid` sets the
                // columns. Rows space by the label cell's padding, not a row
                // gap, so the shut reveals and a shut fold add no height.
                Layout::ChipRows => rsx! {
                    div { class: "chart-chip-grid", style: "display:grid;column-gap:var(--space-2);align-items:center;",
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

/// One row of a chip chart's grid: the label cell, the bar, the count, and the row's reveal
/// spanning the grid. The reveal is mounted shut under every row so opening one is a class
/// change the reveal can ease, not a fresh node.
#[component]
fn ChipBarRow(
    label: Element,
    pct: u32,
    fill_class: &'static str,
    fill_delay: String,
    count: String,
    count_style: &'static str,
    reveal_class: &'static str,
    reveal: Option<Element>,
) -> Element {
    rsx! {
        div { class: "chart-chip-label", style: "padding:var(--space-1) 0;text-align:right;", {label} }
        div { class: "chart-track",
            div { class: "{fill_class}", style: "width:{pct}%;{fill_delay}" }
        }
        span { class: "chart-row-count", style: count_style, "{count}" }
        div { class: reveal_class, style: "grid-column:1 / -1;",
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

/// A `DeckMetrics` tuple as a bar.
fn tuple_bar((label, count, pct): (&'static str, usize, u32)) -> Bar {
    Bar::new(label, u64::try_from(count).unwrap_or(u64::MAX), pct)
}

/// `DeckMetrics` tuples as bars.
fn tuple_bars(bars: &[(&'static str, usize, u32)]) -> Vec<Bar> {
    bars.iter().copied().map(tuple_bar).collect()
}

/// Role bars, every one revealing: a role's tags, or the note that it has none.
fn role_bars(bars: &[(&'static str, usize, u32)]) -> Vec<Bar> {
    bars.iter()
        .copied()
        .map(|(key, count, pct)| Bar {
            label: card_role::label_for_short_name(key).to_owned(),
            ..tuple_bar((key, count, pct))
        })
        .collect()
}

/// Count-based distribution charts (types, roles, oracle tags), rendered as
/// flat sub-blocks: horizontal [`BarChart`]s, the role and oracle tag ones
/// folded past their first [`FOLD_AT`] rows.
///
/// With `role_tags` set, the role chart's labels are chips and a tapped role
/// eases its tags open under its row as [`RoleTags`], one role at a time, the
/// way the Playstyle screen's Card roles table does. The oracle tag chart's
/// labels are chips too, and a tapped tag opens its [`OtagDef`]. `describe_tag`
/// and `on_examples` go to both.
#[component]
pub fn DeckCharts(
    type_bars: Option<Vec<(&'static str, usize, u32)>>,
    category_bars: Option<Vec<(&'static str, usize, u32)>>,
    /// The deck's oracle tags by count (`DeckMetrics::oracle_tag_bars`).
    #[props(default)]
    oracle_tag_bars: Option<Vec<(String, usize, u32)>>,
    /// "?" beside each label; the site passes none.
    type_hint: Option<Element>,
    role_hint: Option<Element>,
    /// "?" beside the Oracle tags label.
    #[props(default)]
    oracle_tag_hint: Option<Element>,
    /// Each role's oracle tags, keyed by the role bar's label
    /// (`DeckMetrics::card_role_tags`).
    #[props(default)]
    role_tags: Option<BTreeMap<&'static str, Vec<String>>>,
    #[props(default)] describe_tag: Option<Callback<String, Option<String>>>,
    #[props(default)] on_examples: Option<Callback<String>>,
) -> Element {
    // A screen that provides [`KeptChips`] gets its open role, role tag and oracle tag back on Back.
    let chips = try_use_context::<KeptChips>();
    let mut selected_role: Signal<Option<String>> =
        use_kept_if(chips.map(|c| c.slot("charts role")), || None);
    let reveal_tags = role_tags.clone().unwrap_or_default();
    let role_reveal = use_callback(move |role: String| {
        let tags = reveal_tags.get(role.as_str()).cloned().unwrap_or_default();
        let kept = chips.map(|c| c.slot(&format!("charts {role} tag")));
        rsx! {
            RoleTags { tags, describe_tag, on_examples, kept }
        }
    });
    let toggle_role = use_callback(move |key: String| {
        if selected_role().as_deref() == Some(key.as_str()) {
            selected_role.set(None);
        } else {
            selected_role.set(Some(key));
        }
    });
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
        if let Some(type_bars) = type_bars.as_ref() {
            BarChart {
                label: "Types",
                bars: tuple_bars(type_bars),
                hint: type_hint,
                orientation: BarOrientation::Horizontal,
                // Wide enough for the longest type label, Planeswalker.
                label_width: "12ch",
            }
        }

        if let Some(cat_bars) = category_bars.as_ref() {
            if !cat_bars.is_empty() {
                if role_tags.is_some() {
                    BarChart {
                        label: "Card roles",
                        bars: role_bars(cat_bars),
                        hint: role_hint,
                        orientation: BarOrientation::Horizontal,
                        on_bar: toggle_role,
                        selected: selected_role(),
                        reveal: role_reveal,
                        fold: true,
                    }
                } else {
                    BarChart {
                        label: "Card roles",
                        bars: role_bars(cat_bars),
                        hint: role_hint,
                        orientation: BarOrientation::Horizontal,
                        // Wide enough for the longest role name, Graveyard Hate.
                        label_width: "14ch",
                        fold: true,
                    }
                }
            }
        }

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

/// The deck's cards per color as [`ColorBars`] under a Colors label, shown
/// in the Mana section in the spacing of the section's other charts. `bars`
/// are [`ColorCounts::bars`] of the deck's metrics.
///
/// [`ColorCounts::bars`]: zwipe_ui::colors::ColorCounts::bars
#[component]
pub fn ColorChart(bars: Vec<ColorBar>, hint: Option<Element>) -> Element {
    rsx! {
        div { class: "color-chart",
            ChartLabel { text: "Colors", hint }
            ColorBars { bars }
        }
    }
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

/// Mana curve (nonland CMC histogram), rendered flat.
#[component]
pub fn ManaCurve(mana_curve_bars: [(usize, u32); 7], hint: Option<Element>) -> Element {
    rsx! {
        div { style: "display:flex;flex-direction:column;gap:var(--space-1);padding:0 var(--space-3);",
            ChartLabel { text: "Mana curve", hint }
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

/// Draw odds: `P(>=1)` per category as horizontal bars, with - and + to step
/// the draw window from turn 0, the opening hand, through later turns. On the
/// draw: `draws = 7 + turn`. `buckets` is `(label, count K)` in the order to
/// show; probabilities recompute live for the selected turn from the deck's
/// engine. The first [`FOLD_AT`] buckets show under the stepper and the rest
/// fold behind a [`SeeMore`] chip.
#[component]
pub fn DrawOdds(
    deck_size: u32,
    buckets: Vec<(&'static str, u32)>,
    hint: Option<Element>,
    /// Each role's oracle tags, keyed by short name (`DeckMetrics::card_role_tags`). Set, a
    /// role's name is the same chip the Distributions chart draws and opens its tags under the
    /// row; unset, every name is plain text. The Land row is plain text either way.
    #[props(default)]
    role_tags: Option<BTreeMap<&'static str, Vec<String>>>,
    #[props(default)] describe_tag: Option<Callback<String, Option<String>>>,
    #[props(default)] on_examples: Option<Callback<String>>,
) -> Element {
    const MAX_TURN: u32 = 20;
    let mut turn = use_signal(|| 0u32);
    // After the first step the rows ease to their new odds instead of growing
    // in again.
    let mut stepped = use_signal(|| false);
    let mut fold_open = use_signal(|| false);
    let toggle_fold = use_callback(move |()| fold_open.toggle());
    // The stepper holds `turn` at MAX_TURN or below, so this never saturates.
    let draws = turn().saturating_add(7);
    // Turn 0 is the opening hand. The label holds the longest heading's
    // width, so the stepper's buttons stay put as the turn steps.
    let heading = match turn() {
        0 => "Odds of \u{2265}1 in opening hand".to_owned(),
        t => format!("Odds of \u{2265}1 by turn {t}"),
    };
    // Map each bucket to its odds in the loop header rather than a
    // `{ let …; rsx! }` block inside the `for` (which confuses Dioxus node
    // diffing and drops the bar-width style on alternating turns).
    let rows: Vec<(&'static str, u32)> = buckets
        .iter()
        .map(|(label, k)| {
            (
                *label,
                whole_percent(draw_odds::p_at_least_one(deck_size, *k, draws)),
            )
        })
        .collect();
    let (shown_rows, folded_rows) = fold_split(&rows, FOLD_AT);
    // A screen that provides [`KeptChips`] gets its open role and role tag back on Back.
    let chips = try_use_context::<KeptChips>();
    let mut selected_role: Signal<Option<String>> =
        use_kept_if(chips.map(|c| c.slot("odds role")), || None);
    // The last opened role, kept through a close so its reveal can ease out.
    let mut shown_role: Signal<Option<String>> = use_signal(|| None);
    let shown_key = shown_role();
    let selected_key = selected_role();
    let reveal_row = reveal_at(selected_key.as_deref(), shown_key.as_deref());
    let chip_row = |index: usize, label: &'static str, pct: u32| {
        let (fill_class, fill_delay) = odds_fill((!stepped()).then_some(index));
        let name = zwipe_core::text::sentence_case(label);
        let at = reveal_row.filter(|at| at.key == label);
        let reveal_class = if at.is_some_and(|at| at.open) {
            "keyword-reveal open"
        } else {
            "keyword-reveal"
        };
        let tags = role_tags
            .as_ref()
            .and_then(|by_short| {
                by_short
                    .iter()
                    .find(|(short, _)| card_role::label_for_short_name(short) == label)
                    .map(|(_, tags)| tags.clone())
            })
            .unwrap_or_default();
        rsx! {
            ChipBarRow {
                label: rsx! {
                    if label == LAND_BUCKET {
                        span { style: "font-size:0.7rem;color:var(--text-primary);opacity:0.9;", "{name}" }
                    } else {
                        button {
                            class: if selected_role().as_deref() == Some(label) { "chip selected" } else { "chip" },
                            title: "{name}",
                            onclick: move |evt: MouseEvent| {
                                evt.stop_propagation();
                                shown_role.set(Some(label.to_owned()));
                                if selected_role().as_deref() == Some(label) {
                                    selected_role.set(None);
                                } else {
                                    selected_role.set(Some(label.to_owned()));
                                }
                            },
                            "{name}"
                        }
                    }
                },
                pct,
                fill_class,
                fill_delay,
                count: format!("{pct}%"),
                count_style: ODDS_COUNT_STYLE,
                reveal_class,
                reveal: at.map(|_| {
                    let kept = chips.map(|c| c.slot(&format!("odds {label} tag")));
                    rsx! {
                        RoleTags { tags, describe_tag, on_examples, kept }
                    }
                }),
            }
        }
    };
    rsx! {
        div { style: "display:flex;flex-direction:column;gap:var(--space-1);padding:0 var(--space-3);",
            div { style: "display:flex;align-items:center;justify-content:center;gap:var(--space-2);",
                // Reuse the combat-filter stepper button: solid background gives
                // native press feedback and suppresses WKWebView's focus ring.
                // Each step is off at its bound, turn 0 or the last turn.
                button {
                    class: "stepper-btn",
                    disabled: turn() == 0,
                    onclick: move |_| { let t = turn(); if t > 0 { turn.set(t - 1); stepped.set(true); } },
                    "aria-label": "Earlier turn",
                    StepGlyph { sign: StepSign::Minus }
                }
                div { class: "chart-label", style: "min-width:26ch;",
                    h3 { class: "chart-title", "{heading}" }
                    if let Some(h) = hint { {h} }
                }
                button {
                    class: "stepper-btn",
                    disabled: turn() >= MAX_TURN,
                    onclick: move |_| { let t = turn(); if t < MAX_TURN { turn.set(t + 1); stepped.set(true); } },
                    "aria-label": "Later turn",
                    StepGlyph { sign: StepSign::Plus }
                }
            }
            if role_tags.is_some() {
                // A grid so the chip column is as wide as the widest chip, as Distributions' is.
                div { class: "chart-chip-grid", style: "display:grid;column-gap:var(--space-2);align-items:center;",
                    for (index, (label, pct)) in shown_rows.iter().copied().enumerate() {
                        {chip_row(index, label, pct)}
                    }
                    if let Some(rest) = folded_rows {
                        Fold { open: fold_open(), subgrid: true,
                            for (index, (label, pct)) in rest.iter().copied().enumerate() {
                                {chip_row(index, label, pct)}
                            }
                        }
                    }
                }
                if folded_rows.is_some() {
                    SeeMore { open: fold_open(), on_toggle: toggle_fold }
                }
            } else {
                for (index, (label, pct)) in shown_rows.iter().copied().enumerate() {
                    OddsRow { label, pct, entrance: (!stepped()).then_some(index) }
                }
                if let Some(rest) = folded_rows {
                    Fold { open: fold_open(),
                        for (index, (label, pct)) in rest.iter().copied().enumerate() {
                            OddsRow { label, pct, entrance: (!stepped()).then_some(index) }
                        }
                    }
                    SeeMore { open: fold_open(), on_toggle: toggle_fold }
                }
            }
        }
    }
}

/// One draw odds bar. A step restyles the bar in place, and its width eases
/// to the new odds.
#[component]
fn OddsRow(
    label: &'static str,
    pct: u32,
    /// The row's place in the entrance's stagger; `None` for a row after a
    /// step, whose bar eases from its last width.
    entrance: Option<usize>,
) -> Element {
    let (class, delay) = odds_fill(entrance);
    rsx! {
        div {
            style: "display:flex;align-items:center;gap:var(--space-2);padding:var(--space-1) 0;",
            span {
                class: "chart-row-label",
                style: "--chart-own-label-w:{DRAW_ODDS_LABEL_WIDTH};font-size:0.7rem;color:var(--text-primary);opacity:0.9;text-align:right;flex-shrink:0;",
                {zwipe_core::text::sentence_case(label)}
            }
            div { class: "chart-track",
                div { class: "{class}", style: "width:{pct}%;{delay}" }
            }
            span {
                class: "chart-row-count",
                style: "font-size:0.7rem;color:var(--text-primary);opacity:0.9;--chart-own-count-w:4ch;text-align:var(--chart-count-align,right);flex-shrink:0;",
                "{pct}%"
            }
        }
    }
}

/// A draw odds bar's class and inline delay: it grows in at its place in the
/// stagger, and after a step it eases from its last width instead.
fn odds_fill(entrance: Option<usize>) -> (&'static str, String) {
    match entrance {
        Some(index) => ("chart-fill chart-bar", bar_delay(index)),
        None => ("chart-fill chart-fill-step", String::new()),
    }
}

/// `probability`, from 0 to 1, as a whole percent rounded half away from
/// zero. NaN and anything below 0 read 0; anything above 1 reads 100.
fn whole_percent(probability: f64) -> u32 {
    let rounded = (probability * 100.0).round();
    (0..=100)
        .rev()
        .find(|&percent| f64::from(percent) <= rounded)
        .unwrap_or(0)
}

/// Per-color mana cost fulfillment: a [`ColorBars`]-style row per color,
/// the pip at the left and the track filled in the color's mana fill to the
/// color's share of sources, a notch on the track at its share of pips, then
/// a check when the sources keep up and the sources share as a percent.
#[component]
pub fn ManaFulfillment(rows: Vec<ManaBalanceRow>, hint: Option<Element>) -> Element {
    if rows.is_empty() {
        return rsx! {};
    }
    rsx! {
        div { class: "color-chart",
            ChartLabel { text: "Mana cost fulfillment", hint }
            for (index, ManaBalanceRow { color, sources_pct, spells_pct, fill_pct, keeps_up }) in rows.iter().enumerate() {
                div {
                    class: "color-bar-row fulfillment-row",
                    role: "group",
                    aria_label: "{color.to_long_name()}: {sources_pct}% of sources, {spells_pct}% of colored pips",
                    i { class: "ms ms-{color.to_short_name().to_lowercase()} ms-cost" }
                    div { class: "color-bar-track fulfillment-track",
                        div {
                            class: "color-bar-fill chart-bar",
                            style: "width: {fill_pct}%; background-color: var({mana_var(*color)}); {bar_delay(index)}",
                        }
                        div {
                            class: "fulfillment-notch",
                            aria_hidden: "true",
                            style: "--fulfillment-notch-at: {spells_pct}%;",
                        }
                    }
                    span { class: "fulfillment-check",
                        if *keeps_up {
                            DockIcon { path: CHECK }
                        }
                    }
                    span {
                        class: "fulfillment-count",
                        style: "font-size:0.75rem;color:var(--text-primary);opacity:0.9;white-space:nowrap;text-align:var(--chart-count-align,right);flex-shrink:0;",
                        "{sources_pct}%"
                    }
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
    fn a_stepped_odds_bar_eases_instead_of_growing_in() {
        let (class, delay) = odds_fill(Some(2));
        assert!(
            class.contains("chart-bar"),
            "the first render grows in: {class}"
        );
        assert_eq!(delay, bar_delay(2));
        let (class, delay) = odds_fill(None);
        assert!(class.contains("chart-fill-step"), "a step eases: {class}");
        assert!(
            !class.contains("chart-bar"),
            "a step never grows in again: {class}"
        );
        assert_eq!(delay, "");
    }

    #[test]
    fn whole_percent_rounds_probabilities() {
        let cases = [
            (0.0, 0),
            (1.0, 100),
            (0.5, 50),
            (0.125, 13),
            (0.004, 0),
            (0.996, 100),
            (0.334, 33),
            (f64::NAN, 0),
            (-0.2, 0),
        ];
        for (probability, want) in cases {
            assert_eq!(
                whole_percent(probability),
                want,
                "probability {probability}"
            );
        }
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
    fn every_role_reveals() {
        let bars = role_bars(
            &[("ramp", 5, 100), ("draw", 3, 60), ("remov", 2, 40)],
        );
        let got: Vec<(&str, u64, u32, bool)> = bars
            .iter()
            .map(|b| (b.key.as_str(), b.count, b.pct, b.revealable))
            .collect();
        assert_eq!(
            got,
            vec![
                ("ramp", 5, 100, true),
                ("draw", 3, 60, true),
                ("remov", 2, 40, true)
            ],
            "the bars keep their order and sizes"
        );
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
