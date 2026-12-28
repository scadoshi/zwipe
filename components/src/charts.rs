//! A deck's mana curve, with the [`ChartLabel`] every chart's heading is.
//!
//! A pure div-bar chart (no canvas, no JS) styled against the theme variables, fed the chart-ready
//! numbers `DeckMetrics` computes, so every client draws the same picture.

use dioxus::prelude::*;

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

/// A column's fill, the text color dimmed.
///
/// The color is the `background-color` longhand, never the `background` shorthand. Dioxus
/// restyles a bar whose value changed by setting the new style and then putting back every old
/// longhand that reads empty, and the longhands of a shorthand holding a `var()` always read
/// empty, so putting them back wipes the color and the bar goes blank.
const COLUMN_FILL: &str = "background-color:var(--text-primary);opacity:0.65";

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
                            style: format!("width:100%;height:{pct}%;{COLUMN_FILL};border-radius:var(--bar-column-radius) var(--bar-column-radius) 0 0;"),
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
}
