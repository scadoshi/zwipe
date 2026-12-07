//! The Activity heatmap while its days load: the kit's empty plot with every cell drawn as an
//! empty day, pulsing like the other ghosts, so the grid's shape shows before its counts.

use dioxus::html::geometry::PixelsVector2D;
use dioxus::prelude::*;
use orangui::{HEAT_LEFT, HEAT_ROWS, HEAT_TOP, HeatCell, HeatGrid, heat_span};

/// The heatmap's ghost, `columns` weeks wide: the loaded plot's scroller, box and cells, each at
/// the empty day's shade, opened on the newest weeks as the loaded grid opens.
#[component]
pub fn HeatCellsGhost(columns: usize) -> Element {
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
                // The loaded heatmap's pinned weekday column, empty: it covers the gutter the
                // scroller's mask leaves opaque, so weeks scrolled under it hide as they do once
                // the grid loads.
                div {
                    class: "heat-axis",
                    style: "width:{HEAT_LEFT}px;height:{height}px;margin-bottom:-{height}px;",
                }
                svg {
                    class: "heat-grid skeleton-heat",
                    style: "width:{width}px;",
                    view_box: "0 0 {width} {height}",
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
