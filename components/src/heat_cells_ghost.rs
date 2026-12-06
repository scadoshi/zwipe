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
