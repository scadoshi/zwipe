//! The Activity heatmap while its days load: the kit's empty plot with every cell drawn as an
//! empty day, pulsing like the other ghosts, so the grid's shape shows before its counts.

use dioxus::prelude::*;
use orangui::{HEAT_LEFT, HEAT_ROWS, HEAT_TOP, HeatCell, HeatGrid, heat_span};

/// The heatmap's ghost, `columns` weeks wide: the loaded plot's box and cells, each at the
/// empty day's shade.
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
        div { class: "chart-scroll heat-scroll", "aria-hidden": "true",
            div { class: "heat-plot", style: "width:{width}px;aspect-ratio:{width} / {height};",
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
