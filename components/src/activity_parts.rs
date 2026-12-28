//! Activity's pieces, the same on the web and in the app: Totals' bar, the year's heatmap, the table behind
//! Card roles and Oracle tags, and Totals' and the sections' ghosts while the screen loads.

use chrono::Local;
use dioxus::prelude::*;
use orangui_core::number;
use zwipe_ui::activity::{self, Bar, HeatLayout, OutcomeRow, RateKind, Split, WEEKDAY_LABELS};
use zwipe_ui::screens::activity as model;
use zwipe_ui::tone::Tone;

use crate::segment_bar::{Mark, Segment, SegmentBar, Values};
use crate::{
    CardRowGhost, ChipTable, ChipTableGhost, ChipTableGhostRow, ChipTableRow, DataBar,
    DataBarGhost, HeatCell, HeatCellsGhost, Heatmap, PlainSectionGhost,
};

/// The Card roles table's ghost names, as wide as the roles' short labels, one per role an
/// account that has swiped for a while holds.
const ROLE_GHOST_CHARS: [u16; 10] = [8, 4, 14, 4, 5, 6, 7, 7, 10, 4];

/// The Oracle tags table's ghost names, as wide as ten often dealt tags' names, one per row it
/// can hold. On a wide window the longest sets where the bars start, so it is as long as the
/// longest of ten such names usually is.
const TAG_GHOST_CHARS: [u16; activity::TAG_ROWS] = [14, 16, 18, 13, 10, 25, 7, 20, 22, 11];

/// Most skipped's ghost names by their words, as long as ten often played cards' names. On a
/// phone the four of two words wrap to a second line, about the share of card names that do.
const PASS_GHOST_NAMES: [&[u16]; 10] = [
    &[6, 11],
    &[14],
    &[13],
    &[8, 11],
    &[10],
    &[12],
    &[12, 9],
    &[16],
    &[15],
    &[11, 13],
];

/// Words as wide as a Most skipped row's count of skips.
const PASS_GHOST_SKIPS: &str = "18 skips";

/// A ghost row's split, a typical spread of the three outcomes.
const GHOST_SPLIT: Split = Split {
    added: 35,
    skipped: 55,
    maybed: 10,
};

/// The [`DataBar`] color a removed share draws in.
const REMOVED_BAR: &str = "removed";

/// A ghost row's removed bar, a typical share.
const GHOST_REMOVED: u32 = 25;

/// The colors a rates table's split bar holds, in the bar's order.
const SPLIT_KEY: [RateKind; 3] = [RateKind::Added, RateKind::Skipped, RateKind::Maybed];

/// Totals, under the counts with no heading of its own: `bars`, what the user's swipes came to,
/// as one bar with each count in its part, over the key that names its colors.
#[component]
pub fn OutcomeTotals(bars: Vec<Bar>) -> Element {
    let segments: Vec<Segment> = bars
        .into_iter()
        .map(|bar| {
            let value = number::with_separators(bar.count);
            Segment {
                mark: Mark::Tone(tone(outcome(bar.tone))),
                fill: "var(--tone)".to_owned(),
                weight: u32::try_from(bar.count).unwrap_or(u32::MAX),
                name: format!("{}, {value}", bar.label),
                key: bar.key,
                value,
            }
        })
        .collect();
    rsx! {
        div { class: "row-enter outcome-totals",
            SegmentBar { segments, values: Values::Inside, label: model::TOTALS }
            OutcomeKey { kinds: RateKind::ALL.to_vec() }
        }
    }
}

/// [`OutcomeTotals`] while the screen loads: one bar and the key's line, the loaded one's size.
#[component]
pub fn ActivityTotalsGhost() -> Element {
    rsx! {
        div { class: "row-enter outcome-totals",
            div { class: "skeleton-bar segments-ghost" }
            span { class: "skeleton-bar ghost-text outcome-key-ghost" }
        }
    }
}

/// The key naming the colors of `kinds`. A screen reader hears each part named instead.
#[component]
fn OutcomeKey(kinds: Vec<RateKind>) -> Element {
    rsx! {
        div { class: "home-week-key outcome-key", "aria-hidden": "true",
            for kind in kinds {
                span { key: "{kind.label()}", class: "home-week-key-item {tone(kind)}",
                    span { class: "home-week-swatch" }
                    {kind.label()}
                }
            }
        }
    }
}

/// Most skipped while it loads: its heading, then its rows, each with its skips before its name.
#[component]
pub fn ActivityPassesGhost() -> Element {
    rsx! {
        PlainSectionGhost { chars: model::PASSES_TITLE.len(), hint: true, class: "row-enter maybeboard-list",
            for (i, name) in PASS_GHOST_NAMES.into_iter().enumerate() {
                CardRowGhost { key: "{i}", name, tag: PASS_GHOST_SKIPS }
            }
        }
    }
}

/// The year while it loads, the screen's last section: its heading, then the heatmap's labels and
/// cells for the year ending today, and its readout tags.
#[component]
pub fn ActivityYearGhost() -> Element {
    let columns = activity::heat_layout(Local::now().date_naive(), &[]).columns;
    rsx! {
        PlainSectionGhost { chars: model::Section::Year.title().len(), class: "row-enter",
            div { class: "web-activity-heat",
                HeatCellsGhost { columns }
                div { class: "heat-readout",
                    div { class: "heat-readout-row",
                        for words in model::READOUT_GHOST_TAGS {
                            span { key: "{words}", class: "tag heat-readout-tag ghost-box", {words} }
                        }
                    }
                }
            }
        }
    }
}

/// Card roles or Oracle tags (`section`) while the screen loads: its head, Oracle tags' key line, then
/// the table as [`OutcomeTable`] draws it, as many rows as it typically holds, each a name, a
/// split bar and a removed bar in their outcomes' colors.
#[component]
pub fn ActivityRatesGhost(section: model::Section) -> Element {
    let (name, chars) = match section {
        model::Section::Roles | model::Section::Year => {
            (model::ROLE_COLUMN, ROLE_GHOST_CHARS.to_vec())
        }
        model::Section::Tags => (model::TAG_COLUMN, TAG_GHOST_CHARS.to_vec()),
    };
    let rows: Vec<ChipTableGhostRow> = chars
        .into_iter()
        .map(|chars| ChipTableGhostRow {
            chars,
            cells: vec![
                rsx! {
                    span { class: "skeleton-bar outcome-split",
                        for (kind , pct) in GHOST_SPLIT.segments() {
                            span { key: "{kind.label()}", class: "outcome-seg {tone(kind)}", style: "--share: {pct};" }
                        }
                    }
                },
                rsx! {
                    DataBarGhost { percent: GHOST_REMOVED, tone: REMOVED_BAR }
                },
            ],
        })
        .collect();
    rsx! {
        PlainSectionGhost { chars: section.title().len(), hint: true, class: "row-enter",
            div { class: "activity-rates",
                if names_its_colors(name) {
                    span { class: "skeleton-bar ghost-text outcome-key-ghost" }
                }
                ChipTableGhost {
                    name,
                    columns: vec![model::SWIPES_COLUMN, model::REMOVED_COLUMN],
                    class: table_class(name),
                    rows,
                }
            }
        }
    }
}

/// The year as the kit's [`Heatmap`]: weekday labels down the left, month labels over the top, a
/// cell per day, opening scrolled to the newest week. Under it `rest`, the year's tags, which a
/// clicked day's take over for a few seconds, and `label`, the year's line. Hovering a day names
/// it in a floating chip.
#[component]
pub fn ActivityHeatmap(layout: HeatLayout, rest: Vec<String>, label: String) -> Element {
    let weekdays: Vec<(usize, String)> = WEEKDAY_LABELS
        .iter()
        .map(|&(row, name)| (row, name.to_owned()))
        .collect();
    let tags: Vec<Vec<String>> = layout
        .cells
        .iter()
        .map(|cell| activity::day_tags(cell).to_vec())
        .collect();
    let chips: Vec<String> = tags.iter().map(|day| day.join(", ")).collect();
    let cells: Vec<HeatCell> = layout
        .cells
        .iter()
        .map(|cell| HeatCell {
            column: cell.column,
            row: cell.row,
            level: cell.level,
            peak: cell.peak,
            key: cell.date.to_string(),
        })
        .collect();
    rsx! {
        Heatmap {
            cells,
            columns: layout.columns,
            months: layout.months,
            weekdays,
            chips,
            tags,
            rest,
            label,
        }
    }
}

/// The table behind Card roles and Oracle tags, in Playstyle's tables' columns: a column named
/// `name` of chips, then per row one bar split into the dealt cards added, skipped and saved to
/// a maybeboard, each segment in its Totals part's color with its percent inside where it
/// fits, and a bar of the added cards later removed. Totals' key right over Card roles names the
/// colors for it; Oracle tags, a table further down where the two stack, has a key of its own.
/// Tapping a row's bars floats every percent in a bubble just under the row, one row at a time;
/// a tap anywhere else, the same bars again or Escape closes it. Tapping a name's chip eases
/// `reveal`'s content for its row open under it, one row at a time, under the whole name when
/// the chip cuts it.
#[component]
pub fn OutcomeTable(
    name: &'static str,
    rows: Vec<OutcomeRow>,
    reveal: Callback<String, Element>,
) -> Element {
    let mut tip_key: Signal<Option<String>> = use_signal(|| None);
    use_effect(move || {
        let Some(key) = tip_key() else {
            return;
        };
        spawn(async move {
            let mut eval = document::eval(TIP_AWAY_JS);
            if eval.send(key.clone()).is_err() {
                return;
            }
            if eval.recv::<bool>().await.is_ok() && tip_key.peek().as_deref() == Some(key.as_str())
            {
                tip_key.set(None);
            }
        });
    });
    let open = tip_key();
    let rows: Vec<ChipTableRow> = rows
        .into_iter()
        .enumerate()
        .map(|(i, row)| {
            let detail = row.detail();
            let is_open = open.as_deref() == Some(row.key.as_str());
            let toggle = move |key: String| {
                move |_: MouseEvent| {
                    if tip_key.peek().as_deref() == Some(key.as_str()) {
                        tip_key.set(None);
                    } else {
                        tip_key.set(Some(key.clone()));
                    }
                }
            };
            let cells = vec![
                Some(rsx! {
                    OutcomeSplit {
                        split: row.split,
                        detail: detail.clone(),
                        open: is_open,
                        ontoggle: toggle(row.key.clone()),
                    }
                }),
                Some(rsx! {
                    RemovedBar { removed: row.removed, index: i, ontoggle: toggle(row.key.clone()) }
                    span {
                        class: if is_open { "outcome-tip open" } else { "outcome-tip" },
                        "data-key": "{row.key}",
                        "aria-hidden": "true",
                        {detail}
                    }
                }),
            ];
            ChipTableRow {
                key: row.key,
                label: row.label,
                revealable: row.revealable,
                cells,
            }
        })
        .collect();
    rsx! {
        div { class: "activity-rates",
            if names_its_colors(name) {
                OutcomeKey { kinds: SPLIT_KEY.to_vec() }
            }
            ChipTable {
                name,
                columns: vec![model::SWIPES_COLUMN, model::REMOVED_COLUMN],
                class: table_class(name),
                names_cut: true,
                rows,
                reveal,
            }
        }
    }
}

/// Watches the page while a row's percents bubble is open, told the row's key first. It sets the
/// bubble over its row instead of under it when the window has no room below and does above,
/// then sends once on a pointer press outside the row's bars and bubble, or on Escape. It stops
/// quietly once that bubble is shut, so a listener left from an earlier opening never closes a
/// later one.
const TIP_AWAY_JS: &str = r"
const key = await dioxus.recv();
const tip = [...document.querySelectorAll('.outcome-tip.open')].find((t) => t.dataset.key === key);
if (tip) {
  const row = tip.closest('tr');
  tip.removeAttribute('data-above');
  const below = tip.getBoundingClientRect();
  const above = row.getBoundingClientRect().top - below.height;
  if (below.bottom > window.innerHeight - 8 && above > 8) tip.setAttribute('data-above', '');
  const live = () => tip.isConnected && tip.classList.contains('open');
  const own = (t) => row.contains(t) && t.closest && t.closest('.outcome-split, .outcome-removed-bar, .outcome-tip');
  const stop = () => {
    document.removeEventListener('pointerdown', down, true);
    document.removeEventListener('keydown', esc, true);
  };
  const down = (e) => {
    if (!live()) return stop();
    if (own(e.target)) return;
    stop();
    dioxus.send(true);
  };
  const esc = (e) => {
    if (!live()) return stop();
    if (e.key !== 'Escape') return;
    stop();
    dioxus.send(true);
  };
  document.addEventListener('pointerdown', down, true);
  document.addEventListener('keydown', esc, true);
}
";

/// A row's dealt cards as one bar: a segment per outcome with a share, as wide as its share and
/// never too thin to see, its percent inside when the segment has room. The bar is a button,
/// the row's one keyboard stop, that toggles its row's percents bubble; `open` says whether the
/// bubble shows, and `detail`, what it reads, names the button for a screen reader.
#[component]
fn OutcomeSplit(
    split: Split,
    detail: String,
    open: bool,
    ontoggle: EventHandler<MouseEvent>,
) -> Element {
    rsx! {
        button {
            r#type: "button",
            class: "outcome-split",
            "aria-label": "{detail}",
            "aria-expanded": "{open}",
            onclick: move |evt| ontoggle.call(evt),
            for (kind , pct) in split.segments().into_iter().filter(|(_, pct)| *pct > 0) {
                span { key: "{kind.label()}", class: "outcome-seg {tone(kind)}", style: "--share: {pct};",
                    span { class: "outcome-seg-value", "aria-hidden": "true", "{pct}%" }
                }
            }
        }
    }
}

/// A row's removed share as Playstyle's bar with the percent inside, `index` the row's place; an
/// empty track with nothing added to take a share of. A tap toggles its row's percents bubble as
/// the split bar does; the keyboard reaches the bubble through the split bar alone, one stop a
/// row.
#[component]
fn RemovedBar(removed: Option<u32>, index: usize, ontoggle: EventHandler<MouseEvent>) -> Element {
    rsx! {
        span {
            class: "outcome-removed-bar",
            onclick: move |evt| ontoggle.call(evt),
            DataBar {
                percent: removed.unwrap_or(0),
                tone: REMOVED_BAR,
                value: removed.map_or_default(|pct| format!("{pct}%")),
                index,
            }
        }
    }
}

/// Whether the table whose first column is `name` draws the key to its split's colors.
fn names_its_colors(name: &str) -> bool {
    name == model::TAG_COLUMN
}

/// The classes of the table whose first column is `name`: Oracle tags' takes one more, for the
/// room a phone holds its names to. A role's short name always shows whole.
fn table_class(name: &str) -> &'static str {
    if name == model::TAG_COLUMN {
        "outcome-table outcome-tags"
    } else {
        "outcome-table"
    }
}

/// The class that colors an outcome's segment, bar and key swatch, in Totals and the tables alike.
fn tone(kind: RateKind) -> &'static str {
    match kind {
        RateKind::Added => "outcome-added",
        RateKind::Skipped => "outcome-skipped",
        RateKind::Maybed => "outcome-maybed",
        RateKind::Removed => "outcome-removed",
    }
}

/// The outcome a Totals bar in `tone` counts. Every bar zwipe-ui hands Totals has one of the
/// first four tones; any other reads as a skip's gray.
fn outcome(tone: Option<Tone>) -> RateKind {
    match tone {
        Some(Tone::Add) => RateKind::Added,
        Some(Tone::SetAside) => RateKind::Maybed,
        Some(Tone::Remove) => RateKind::Removed,
        Some(Tone::Pass | Tone::Skip | Tone::Undo) | None => RateKind::Skipped,
    }
}

#[cfg(test)]
mod tests {
    use zwipe_core::http::contracts::suggestions::HttpSwipeOutcomes;

    use super::*;

    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn a_rates_ghost_draws_the_loaded_tag_table_s_rows_with_no_show_chips() {
        let html = render(|| rsx! { ActivityRatesGhost { section: model::Section::Tags } });
        assert!(
            html.contains("data-table tag-data-table outcome-table"),
            "{html}"
        );
        assert!(!html.contains("activity-rate-chips"), "{html}");
        assert_eq!(
            html.matches("skeleton-bar outcome-split").count(),
            activity::TAG_ROWS,
            "as many rows as the table holds: {html}"
        );
        assert_eq!(
            html.matches("skeleton-bar data-bar data-bar-removed")
                .count(),
            activity::TAG_ROWS,
            "each row ghosts its removed bar: {html}"
        );
    }

    #[test]
    fn only_oracle_tags_names_are_held_to_a_phone_s_room() {
        let html = render(|| rsx! { ActivityRatesGhost { section: model::Section::Tags } });
        assert!(html.contains("outcome-table outcome-tags"), "{html}");
        let html = render(|| rsx! { ActivityRatesGhost { section: model::Section::Roles } });
        assert!(!html.contains("outcome-tags"), "{html}");
    }

    fn row(key: &str, revealable: bool, split: Split, removed: Option<u32>) -> OutcomeRow {
        OutcomeRow {
            key: key.to_owned(),
            label: key.to_owned(),
            revealable,
            split,
            removed,
        }
    }

    #[test]
    fn a_row_splits_one_bar_by_outcome_beside_its_removed_bar() {
        let html = crate::test_render::render(move || {
            rsx! {
                OutcomeTable {
                    name: model::ROLE_COLUMN,
                    rows: vec![
                        row("ramp", true, Split { added: 40, skipped: 60, maybed: 0 }, Some(25)),
                        row("draw", false, Split { added: 0, skipped: 100, maybed: 0 }, None),
                    ],
                    reveal: |_| rsx! {},
                }
            }
        });
        assert!(
            html.contains("data-table tag-data-table outcome-table"),
            "{html}"
        );
        assert_eq!(
            html.matches("outcome-seg outcome-").count(),
            3,
            "an outcome with no share has no segment: {html}"
        );
        assert!(html.contains("--share: 40;"), "{html}");
        assert!(
            html.contains(
                r#"aria-label="Added 40%, Skipped 60%, Maybeboard 0%, Removed 25% of added""#
            ),
            "{html}"
        );
        assert_eq!(
            html.matches(r#"animation-delay:0ms;">25%<"#).count(),
            1,
            "{html}"
        );
        assert_eq!(
            html.matches(r#"animation-delay:45ms;"></span></span>"#)
                .count(),
            1,
            "nothing added, no removed share: {html}"
        );
        assert_eq!(
            html.matches("home-week-swatch").count(),
            0,
            "Totals' key names Card roles' colors: {html}"
        );
        assert_eq!(
            html.matches(r#"class="outcome-tip""#).count(),
            2,
            "a shut bubble per row: {html}"
        );
        assert_eq!(
            html.matches(r#"aria-expanded="false""#).count(),
            2,
            "{html}"
        );
        assert_eq!(
            html.matches(r#"title=""#).count(),
            2,
            "only each row's name carries a title, never its bars: {html}"
        );
        assert_eq!(html.matches("stat-chip-muted").count(), 1, "{html}");
    }

    #[test]
    fn totals_names_each_part_with_its_count_and_an_outcome_of_none_has_no_part() {
        let html = crate::test_render::render(|| {
            let outcomes = HttpSwipeOutcomes {
                added: 2_431,
                skipped: 3_038,
                maybed: 0,
                removed: 642,
            };
            rsx! { OutcomeTotals { bars: activity::outcome_bars(&outcomes) } }
        });
        for want in [
            r#"class="home-colors-seg outcome-added""#,
            r#"class="home-colors-seg outcome-skipped""#,
            r#"class="home-colors-seg empty outcome-maybed""#,
            r#"class="home-colors-seg outcome-removed""#,
            r#"aria-label="Added, 2,431""#,
            r#"aria-label="Removed, 642""#,
            ">3,038</span>",
        ] {
            assert!(html.contains(want), "{want}: {html}");
        }
        assert_eq!(html.matches("home-week-swatch").count(), 4, "{html}");
    }

    #[test]
    fn oracle_tags_alone_names_its_colors_and_so_does_its_ghost() {
        for (name, section, swatches) in [
            (model::ROLE_COLUMN, model::Section::Roles, 0),
            (model::TAG_COLUMN, model::Section::Tags, 3),
        ] {
            let html = crate::test_render::render(move || {
                rsx! { OutcomeTable { name, rows: vec![], reveal: |_| rsx! {} } }
            });
            assert_eq!(html.matches("home-week-swatch").count(), swatches, "{html}");
            let html = crate::test_render::render(move || rsx! { ActivityRatesGhost { section } });
            assert_eq!(html.contains("outcome-key-ghost"), swatches > 0, "{html}");
        }
    }

    #[test]
    fn a_rates_ghost_draws_the_tag_table_s_rows_in_color_and_no_words() {
        let html = render(|| rsx! { ActivityRatesGhost { section: model::Section::Tags } });
        assert_eq!(
            html.matches("data-table-ghost-label").count(),
            activity::TAG_ROWS,
            "as many rows as the table holds: {html}"
        );
        assert_eq!(
            html.matches("skeleton-bar outcome-split").count(),
            activity::TAG_ROWS,
            "{html}"
        );
        assert!(html.contains("outcome-key-ghost"), "{html}");
        assert!(!html.contains(model::SWIPES_COLUMN), "{html}");
    }

    #[test]
    fn the_most_skipped_ghost_draws_its_skips_before_a_name_that_can_wrap() {
        let html = render(|| rsx! { ActivityPassesGhost {} });
        assert_eq!(
            html.matches("card-row-stat ghost-box\">18 skips").count(),
            PASS_GHOST_NAMES.len(),
            "{html}"
        );
        let heading: &[u16] = &[12];
        let bars = PASS_GHOST_NAMES
            .into_iter()
            .chain([heading])
            .flatten()
            .count();
        assert_eq!(
            html.matches("skeleton-bar ghost-text\" style=\"width: ")
                .count(),
            bars,
            "a bar per word: {html}"
        );
        assert!(html.contains("ch;\"></span> <span"), "{html}");
    }

    #[test]
    fn the_year_ghost_draws_a_bar_per_month_and_weekday() {
        let html = render(|| rsx! { ActivityYearGhost {} });
        let months = activity::heat_layout(Local::now().date_naive(), &[]).months;
        assert_eq!(
            html.matches("heat-label-ghost heat-month").count(),
            months.len(),
            "{html}"
        );
        assert_eq!(
            html.matches("heat-label-ghost\"").count(),
            WEEKDAY_LABELS.len().saturating_mul(2),
            "in the pinned column and in the grid: {html}"
        );
    }

    #[test]
    fn the_year_ghost_holds_its_heading_the_heatmap_and_its_tags() {
        let html = render(|| rsx! { ActivityYearGhost {} });
        assert!(html.contains("home-section-head"), "{html}");
        assert_eq!(
            html.matches("heat-readout-tag").count(),
            model::READOUT_GHOST_TAGS.len(),
            "{html}"
        );
        assert!(!html.contains("outcome-totals"), "{html}");
    }

    #[test]
    fn the_totals_ghost_draws_one_bar_its_key_and_no_heading() {
        let html = render(|| rsx! { ActivityTotalsGhost {} });
        assert!(!html.contains("home-section-head"), "{html}");
        assert_eq!(html.matches("segments-ghost").count(), 1, "{html}");
        assert_eq!(html.matches("outcome-key-ghost").count(), 1, "{html}");
        assert!(!html.contains("deck-fold folded"), "{html}");
    }
}
