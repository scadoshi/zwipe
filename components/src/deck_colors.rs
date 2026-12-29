//! A deck's Colors: three bars of the same colors under one another, the cards that have each
//! color, the share of the colored costs that ask for it and the share of the mana sources that
//! make it, with the colors whose sources fall short named beside the heading.

use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_core::domain::deck::deck_metrics::ManaBalanceRow;
use zwipe_ui::colors::{Bar, ColorCounts};

use crate::GhostText;
use crate::charts::ChartLabel;
use crate::mana_fill::pip_and_fill;
use crate::segment_bar::{Mark, Segment, SegmentBar, Values};

/// The three bars' names, in order.
const LABELS: [&str; 3] = ["Cards", "Costs", "Sources"];

/// `color`'s segment, `weight` wide and reading `value`, named `name` after the color.
fn segment(color: Option<Color>, weight: u32, value: String, name: &str) -> Segment {
    let (pip, fill) = pip_and_fill(color);
    let color = color.map_or_else(|| "Colorless".to_owned(), |color| color.to_long_name());
    Segment {
        mark: Mark::Symbol(format!("ms ms-{pip} ms-cost")),
        key: pip,
        fill,
        weight,
        value,
        name: format!("{color}: {name}"),
    }
}

/// The cards per color as segments, colorless last.
pub(crate) fn card_segments(counts: ColorCounts) -> Vec<Segment> {
    counts
        .bars()
        .into_iter()
        .map(|Bar { color, count, .. }| {
            let cards = if count == 1 { "card" } else { "cards" };
            segment(color, count, count.to_string(), &format!("{count} {cards}"))
        })
        .collect()
}

/// Every color's share in percent, read from its row by `pct`; a color with no row has none.
fn share_segments(
    rows: &[ManaBalanceRow],
    pct: fn(&ManaBalanceRow) -> u32,
    of: &str,
) -> Vec<Segment> {
    Color::all()
        .into_iter()
        .map(|color| {
            let pct = rows.iter().find(|row| row.color == color).map_or(0, pct);
            segment(
                Some(color),
                pct,
                format!("{pct}%"),
                &format!("{pct}% of {of}"),
            )
        })
        .collect()
}

/// The deck's colors under a Colors label: `counts` as Cards, and with a colored cost in the deck
/// `balance` as Costs and Sources and, beside the heading, the colors that don't keep up. They
/// are known only once the deck loads, so they stand where they move nothing.
#[component]
pub fn DeckColors(
    counts: ColorCounts,
    balance: Vec<ManaBalanceRow>,
    hint: Option<Element>,
) -> Element {
    let short: Vec<Color> = balance
        .iter()
        .filter(|row| !row.keeps_up)
        .map(|row| row.color)
        .collect();
    let aside = (!short.is_empty()).then(|| rsx! { ShortLine { colors: short } });
    let [cards, costs, sources] = LABELS;
    rsx! {
        div { class: "chart-block",
            ChartLabel { text: "Colors", hint, aside }
            div { class: "deck-colors",
                div { class: "deck-colors-bars",
                    span { class: "chart-row-label", "aria-hidden": "true", {cards} }
                    SegmentBar { segments: card_segments(counts), values: Values::Inside, label: cards }
                    if !balance.is_empty() {
                        span { class: "chart-row-label", "aria-hidden": "true", {costs} }
                        SegmentBar {
                            segments: share_segments(&balance, |row| row.spells_pct, "colored costs"),
                            values: Values::Inside,
                            label: costs,
                        }
                        span { class: "chart-row-label", "aria-hidden": "true", {sources} }
                        SegmentBar {
                            segments: share_segments(&balance, |row| row.sources_pct, "sources"),
                            values: Values::Inside,
                            label: sources,
                        }
                    }
                }
            }
        }
    }
}

/// The colors whose share of sources trails their share of costs, by pip.
#[component]
fn ShortLine(colors: Vec<Color>) -> Element {
    rsx! {
        span { class: "deck-colors-short",
            "Short on "
            for color in colors {
                i {
                    key: "{color.to_short_name()}",
                    class: "ms ms-{color.to_short_name().to_lowercase()} ms-cost",
                    role: "img",
                    "aria-label": color.to_long_name(),
                }
                " "
            }
            "sources"
        }
    }
}

/// [`DeckColors`]' three bars while the deck loads, each the loaded bar's size.
#[component]
pub(crate) fn DeckColorsGhost() -> Element {
    rsx! {
        div { class: "deck-colors",
            div { class: "deck-colors-bars",
                for label in LABELS {
                    span { key: "{label}", class: "chart-row-label",
                        GhostText { chars: u16::try_from(label.len()).unwrap_or(5) }
                    }
                    div { class: "skeleton-bar segments-ghost" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(color: Color, spells_pct: u32, sources_pct: u32, keeps_up: bool) -> ManaBalanceRow {
        ManaBalanceRow {
            color,
            sources_pct,
            spells_pct,
            keeps_up,
        }
    }

    fn colors(cards: [u32; 5], colorless: u32, balance: Vec<ManaBalanceRow>) -> String {
        crate::test_render::render(move || {
            rsx! { DeckColors { counts: ColorCounts { cards, colorless }, balance } }
        })
    }

    #[test]
    fn a_color_that_falls_short_is_named_under_the_bars() {
        let html = colors(
            [0, 13, 0, 23, 0],
            11,
            vec![
                row(Color::Blue, 40, 20, false),
                row(Color::Red, 60, 80, true),
            ],
        );
        for name in [
            "Blue: 13 cards",
            "Colorless: 11 cards",
            "Blue: 40% of colored costs",
            "Red: 80% of sources",
        ] {
            assert!(
                html.contains(&format!(r#"aria-label="{name}""#)),
                "{name}: {html}"
            );
        }
        let line = html.split_once("Short on ").expect("the line").1;
        assert!(line.contains(r#"aria-label="Blue""#), "{line}");
        assert!(!line.contains(r#"aria-label="Red""#), "{line}");
    }

    /// The page can't know before the deck loads whether a color falls short, so the words stand in
    /// the heading's own row, which its gray already holds, and move nothing under them.
    #[test]
    fn the_colors_that_fall_short_stand_in_the_heading_s_row() {
        let html = colors([0, 13, 0, 0, 0], 0, vec![row(Color::Blue, 100, 20, false)]);
        let (heading, bars) = html.split_once(r#"class="deck-colors""#).expect("the bars");
        assert!(heading.contains(r#"class="chart-aside""#), "{heading}");
        assert!(heading.contains("Short on "), "{heading}");
        assert!(!bars.contains("Short on "), "{bars}");
    }

    #[test]
    fn colors_that_keep_up_say_nothing() {
        let html = colors([0, 0, 0, 0, 20], 0, vec![row(Color::Green, 100, 100, true)]);
        assert!(!html.contains("Short on"), "{html}");
    }

    #[test]
    fn a_deck_with_no_colored_cost_has_its_cards_alone() {
        let html = colors([0; 5], 60, Vec::new());
        assert!(html.contains(">Cards<"), "{html}");
        assert!(
            !html.contains(">Costs<") && !html.contains(">Sources<"),
            "{html}"
        );
    }
}
