//! Activity's pieces, the same on the web and in the app: the year's heatmap and the Show row over
//! the role and tag charts.

use dioxus::prelude::*;
use zwipe_ui::activity::{self, HeatLayout, RateKind, WEEKDAY_LABELS};
use zwipe_ui::screens::activity as model;

use crate::{Chip, HeatCell, Heatmap};

/// A year's week columns, the heatmap's width while it loads.
pub const ACTIVITY_GHOST_COLUMNS: usize = 54;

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
        div { class: "chip-row activity-rate-chips",
            span { class: "chip-row-label", {model::SHOW} }
            for choice in RateKind::ALL {
                Chip {
                    key: "{choice.label()}",
                    selected: rate == choice,
                    onclick: move |_| on_pick.call(choice),
                    "{choice.label()}"
                }
            }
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
}
