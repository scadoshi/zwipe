//! The Activity heatmap while its days load: the kit's empty plot with every cell drawn as an
//! empty day and a bar for every month and weekday name, pulsing like the other ghosts, so the
//! grid's shape shows before its counts.

use chrono::Local;
use dioxus::html::geometry::PixelsVector2D;
use dioxus::prelude::*;
use orangui::{
    HEAT_CELL, HEAT_LEFT, HEAT_ROWS, HEAT_TOP, HEATMAP_PARTS, HeatCell, HeatGrid, heat_span,
    use_open_on_newest,
};
use zwipe_ui::activity::{self, WEEKDAY_LABELS};

/// A label ghost's width and height in SVG units: three characters of the label's 9px type, and
/// a text bar's share of its line.
const LABEL_WIDTH: f64 = 16.2;
/// See [`LABEL_WIDTH`].
const LABEL_HEIGHT: f64 = 7.2;
/// A month name's baseline over the grid's top, as the kit's heatmap draws it.
const MONTH_RISE: f64 = 4.0;
/// A weekday name's baseline over its cell's foot, as the kit's heatmap draws it.
const WEEKDAY_RISE: f64 = 2.0;

/// A label's ghost standing on `baseline` with its left at `x`.
fn label(class: &'static str, x: f64, baseline: f64) -> Element {
    rsx! {
        rect {
            class,
            x: "{x}",
            y: "{baseline - LABEL_HEIGHT}",
            width: "{LABEL_WIDTH}",
            height: "{LABEL_HEIGHT}",
        }
    }
}

/// The weekday names' ghosts, on the rows the loaded heatmap names.
fn weekdays() -> Element {
    rsx! {
        for (row , _) in WEEKDAY_LABELS {
            {label("heat-label-ghost", 0.0, HEAT_TOP + heat_span(row) + HEAT_CELL - WEEKDAY_RISE)}
        }
    }
}

/// The heatmap's ghost, `columns` weeks wide: the loaded plot's scroller, box, labels and cells,
/// each cell at the empty day's shade, opened on the newest weeks as the loaded grid opens. The
/// months stand where they do in the year ending today.
#[component]
pub fn HeatCellsGhost(columns: usize) -> Element {
    let months = use_hook(|| activity::heat_layout(Local::now().date_naive(), &[]).months);
    // The loaded grid's own script, which reads the month ghosts as it reads the names.
    use_open_on_newest(HEATMAP_PARTS);
    let width = HEAT_LEFT + heat_span(columns);
    let height = HEAT_TOP + heat_span(HEAT_ROWS);
    let cells: Vec<HeatCell> = (0..columns)
        .flat_map(|column| {
            (0..HEAT_ROWS).map(move |row| HeatCell {
                column,
                row,
                level: 0,
                peak: false,
                key: format!("{column}-{row}"),
            })
        })
        .collect();
    rsx! {
        div {
            class: "chart-scroll scroll-fade-x heat-scroll",
            "aria-hidden": "true",
            onmounted: move |event| async move {
                // A failed scroll leaves the ghost on its oldest weeks.
                let _ = event
                    .data()
                    .scroll(PixelsVector2D::new(width, 0.0), ScrollBehavior::Instant)
                    .await;
            },
            div { class: "heat-plot", style: "width:{width}px;aspect-ratio:{width} / {height};",
                // The loaded heatmap's pinned weekday column: it covers the gutter the
                // scroller's mask leaves opaque, so weeks scrolled under it hide as they do once
                // the grid loads.
                div {
                    class: "heat-axis",
                    style: "width:{HEAT_LEFT}px;height:{height}px;margin-bottom:-{height}px;",
                    svg {
                        width: "100%",
                        height: "100%",
                        view_box: "0 0 {HEAT_LEFT} {height}",
                        {weekdays()}
                    }
                }
                svg {
                    class: "heat-grid skeleton-heat",
                    style: "width:{width}px;",
                    view_box: "0 0 {width} {height}",
                    for (column , _) in months {
                        {label("heat-label-ghost heat-month", HEAT_LEFT + heat_span(column), HEAT_TOP - MONTH_RISE)}
                    }
                    {weekdays()}
                    HeatGrid { cells, left: HEAT_LEFT, top: HEAT_TOP }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ghost_pins_an_empty_weekday_column_over_its_grid_as_the_loaded_heatmap_does() {
        let mut dom =
            VirtualDom::new_with_props(HeatCellsGhost, HeatCellsGhostProps { columns: 53 });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let axis = html
            .find("class=\"heat-axis\"")
            .unwrap_or_else(|| panic!("{html}"));
        let grid = html
            .find("heat-grid skeleton-heat")
            .unwrap_or_else(|| panic!("{html}"));
        assert!(axis < grid, "the axis comes before the grid: {html}");
        assert!(
            !html.contains("<text"),
            "no weekday names in a ghost: {html}"
        );
    }
}
