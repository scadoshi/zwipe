//! Activity's pieces, the same on the web and in the app: the year's heatmap and the Show row over
//! the role and tag charts, and Totals' and the sections' ghosts while the screen loads.

use dioxus::prelude::*;
use zwipe_ui::activity::{self, HeatLayout, RateKind, WEEKDAY_LABELS};
use zwipe_ui::screens::activity as model;

use crate::{
    ChipBarsGhost, ChipGhost, GhostText, HeatCell, HeatCellsGhost, Heatmap, PickRow,
    PlainSectionGhost,
};

/// A year's week columns, the heatmap's width while it loads.
pub const ACTIVITY_GHOST_COLUMNS: usize = 54;

/// The Card roles chart's ghost chips, as wide as the roles' short labels.
const ROLE_GHOST_CHIPS: [u16; 6] = [4, 4, 5, 5, 5, 5];

/// The Oracle tags chart's ghost chips, as wide as typical tag slugs, one per row it can hold.
const TAG_GHOST_CHIPS: [u16; activity::TAG_ROWS] = [6, 9, 12, 8, 15, 7, 10, 6, 11, 9];

/// The Totals chart's ghost columns, as tall as a typical spread of outcomes.
const TOTALS_GHOST_HEIGHTS: [u8; 4] = [70, 100, 20, 35];

/// The Totals chart's ghost labels, as wide as the four outcomes' labels.
const TOTALS_GHOST_LABELS: [u16; 4] = [5, 7, 10, 7];

/// Totals while it loads, under the counts with no heading as when loaded: the chart's title,
/// columns and labels.
#[component]
pub fn ActivityTotalsGhost() -> Element {
    rsx! {
        div { class: "row-enter activity-ghost-chart",
            div { class: "chart-label",
                span { class: "chart-title ghost-box", {model::TOTALS} }
            }
            div { class: "activity-ghost-bars",
                for (i, pct) in TOTALS_GHOST_HEIGHTS.into_iter().enumerate() {
                    div { key: "{i}", class: "activity-ghost-column",
                        div { class: "skeleton-bar activity-ghost-bar", style: "height:{pct}%;" }
                    }
                }
            }
            div { class: "activity-ghost-labels",
                for (i, chars) in TOTALS_GHOST_LABELS.into_iter().enumerate() {
                    span { key: "{i}", class: "activity-ghost-label", GhostText { chars } }
                }
            }
        }
    }
}

/// The year while it loads, the screen's last section: its heading, then the heatmap's cells and
/// its readout tags.
#[component]
pub fn ActivityYearGhost() -> Element {
    rsx! {
        PlainSectionGhost { chars: model::Section::Year.title().len(), class: "row-enter",
            div { class: "web-activity-heat",
                HeatCellsGhost { columns: ACTIVITY_GHOST_COLUMNS }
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

/// Card roles or Oracle tags (`section`) while the screen loads: its head, then the Show row as
/// [`RateChips`] draws it, with the default lit, and a chip chart as many rows as it typically
/// holds.
#[component]
pub fn ActivityRatesGhost(section: model::Section) -> Element {
    let chips = match section {
        model::Section::Roles | model::Section::Year => ROLE_GHOST_CHIPS.to_vec(),
        model::Section::Tags => TAG_GHOST_CHIPS.to_vec(),
    };
    rsx! {
        PlainSectionGhost { chars: section.title().len(), hint: true, class: "row-enter",
            div { class: "activity-rates",
                div { class: "chip-row activity-rate-chips", "aria-hidden": "true",
                    span { class: "chip-row-label ghost-box", {model::SHOW} }
                    for kind in RateKind::ALL {
                        ChipGhost { key: "{kind.label()}", label: kind.label(), selected: kind == RateKind::default() }
                    }
                }
                ChipBarsGhost { chips, suffixed: true }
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

/// The Show row over the role and tag charts: the plain label, then Added, Skipped, Maybeboard
/// and Removed, `rate` lit. Both sections draw it over one pick, so a pick in either switches
/// both.
#[component]
pub fn RateChips(rate: RateKind, on_pick: EventHandler<RateKind>) -> Element {
    rsx! {
        PickRow {
            label: model::SHOW,
            choices: RateKind::ALL.map(|kind| (kind, kind.label())).to_vec(),
            picked: rate,
            on_pick,
            class: "activity-rate-chips",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_show_row_lights_one_rate_and_its_label_is_plain_text() {
        let mut dom = VirtualDom::new(|| {
            rsx! {
                RateChips { rate: RateKind::ALL[1], on_pick: |_| {} }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains(r#"<span class="chip-row-label">Show</span>"#),
            "{html}"
        );
        assert_eq!(html.matches("chip selected").count(), 1, "{html}");
        assert_eq!(
            html.matches(r#"<button type="button" class="chip"#).count(),
            RateKind::ALL.len(),
            "{html}"
        );
    }

    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn a_rates_ghost_draws_the_loaded_show_row_and_a_tag_chart_s_rows() {
        let html = render(|| rsx! { ActivityRatesGhost { section: model::Section::Tags } });
        assert!(html.contains("chip-row activity-rate-chips"), "{html}");
        assert_eq!(html.matches("chip selected ghost-box").count(), 1, "{html}");
        assert_eq!(
            html.matches("chart-track").count(),
            activity::TAG_ROWS,
            "as many rows as the chart holds: {html}"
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
        assert!(!html.contains("activity-ghost-column"), "{html}");
    }

    #[test]
    fn the_totals_ghost_draws_a_column_per_outcome_and_no_heading() {
        let html = render(|| rsx! { ActivityTotalsGhost {} });
        assert!(!html.contains("home-section-head"), "{html}");
        assert_eq!(
            html.matches("activity-ghost-column").count(),
            TOTALS_GHOST_HEIGHTS.len(),
            "{html}"
        );
        assert!(!html.contains("deck-fold folded"), "{html}");
    }
}
