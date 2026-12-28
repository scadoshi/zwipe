//! Colors as horizontal bars: one row per color in WUBRG order, then
//! colorless, each with its mana pip at the left, a track filled in the
//! color's mana fill to the bar's share, and the count at the end.
//!
//! Home's Colors panel, Playstyle's Colors section and a deck's Mana
//! section all draw [`ColorBars`] from [`zwipe_ui::colors::Bar`]s, so every
//! color count in the app and on the site has one look. The rows are the
//! `chart-rows` every horizontal chart draws (`magic.css`); each fill is one
//! of `--mana-white` through `--mana-green`, and the colorless bar a muted
//! neutral.

use std::iter;

use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_ui::colors::Bar;

/// The fill of the colorless bar, which has no mana variable.
const COLORLESS_FILL: &str = "var(--text-muted)";

/// The CSS custom property holding `color`'s mana fill, `--mana-white` through
/// `--mana-green`: what the color bars fill with.
#[must_use]
pub fn mana_var(color: Color) -> &'static str {
    match color {
        Color::White => "--mana-white",
        Color::Blue => "--mana-blue",
        Color::Black => "--mana-black",
        Color::Red => "--mana-red",
        Color::Green => "--mana-green",
    }
}

/// The mana pip class suffix and the fill for `color`, colorless when `None`: `("w",
/// "var(--mana-white)")` through `("g", "var(--mana-green)")`, then `("c", COLORLESS_FILL)`.
pub(crate) fn pip_and_fill(color: Option<Color>) -> (String, String) {
    match color {
        Some(color) => (
            color.to_short_name().to_lowercase(),
            format!("var({})", mana_var(color)),
        ),
        None => ("c".to_owned(), COLORLESS_FILL.to_owned()),
    }
}

/// The bars in the order given: the mana pip at the left, the track filled
/// in the color's mana variable (a muted neutral for colorless) to the bar's
/// share, and the count right-aligned at the end. A zero count draws its pip
/// and count over an empty track.
///
/// Every row keeps its fill, an empty one at zero width with no edge, so a
/// count that falls to zero or rises from it eases like any other change.
#[component]
pub fn ColorBars(bars: Vec<Bar>) -> Element {
    let rows = bars.into_iter().map(|bar| {
        let (pip, fill) = pip_and_fill(bar.color);
        let (class, width) = if bar.count > 0 {
            ("color-bar-fill chart-bar", bar.pct)
        } else {
            ("color-bar-fill chart-bar empty", 0)
        };
        (pip, fill, bar.count, class, width)
    });
    rsx! {
        div { class: "color-bars chart-rows",
            for (index, (pip, fill, count, class, width)) in rows.enumerate() {
                div { key: "{pip}", class: "chart-row color-bar-row",
                    i { class: "ms ms-{pip} ms-cost" }
                    div { class: "chart-track",
                        div {
                            class,
                            style: "width: {width}%; background-color: {fill}; {crate::charts::bar_delay(index)}",
                        }
                    }
                    span { class: "chart-row-count", "{count}" }
                }
            }
        }
    }
}

/// The ghost bars' widths, in percent, white to green then colorless: a typical spread.
const COLOR_GHOST_WIDTHS: [u32; 6] = [55, 40, 30, 65, 45, 20];

/// [`ColorBars`] while its counts load: a row per color then colorless, each a ghost pip and a
/// ghost bar tinted in the row's fill and a ghost count, the loaded bars' size so the swap stays
/// in place.
#[component]
pub fn ColorBarsGhost() -> Element {
    let fills = Color::all()
        .into_iter()
        .map(|color| format!("var({})", mana_var(color)))
        .chain(iter::once(COLORLESS_FILL.to_owned()));
    rsx! {
        div { class: "color-bars chart-rows",
            for (i, (fill, width)) in fills.zip(COLOR_GHOST_WIDTHS).enumerate() {
                div { key: "{i}", class: "chart-row color-bar-row",
                    div { class: "skeleton-bar color-bar-pip-ghost skeleton-tinted", style: "--tone: {fill};" }
                    div { class: "skeleton-bar chart-track",
                        div { class: "color-bar-fill-ghost", style: "width: {width}%; --tone: {fill};" }
                    }
                    div { class: "skeleton-bar color-bar-count-ghost" }
                }
            }
        }
    }
}
