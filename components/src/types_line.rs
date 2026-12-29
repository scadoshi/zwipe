//! A deck's Types: one line, a segment per type the deck holds, as wide as its share, with
//! Magic's own symbol for the type and its count inside.

use dioxus::prelude::*;
use zwipe_ui::deck::type_symbol::TypeSymbol;

use crate::charts::ChartLabel;
use crate::segment_bar::{Mark, Segment, SegmentBar, Values};

/// The chart's title.
const TYPES: &str = "Types";

/// `counts` as one line under a Types label, whose "?" is `hint` and whose average is `aside`.
#[component]
pub fn TypesLine(
    counts: Vec<(TypeSymbol, usize)>,
    hint: Option<Element>,
    #[props(default)] aside: Option<String>,
) -> Element {
    let segments: Vec<Segment> = counts
        .into_iter()
        .map(|(symbol, count)| {
            let cards = if count == 1 { "card" } else { "cards" };
            Segment {
                key: symbol.name().to_owned(),
                mark: Mark::Symbol(symbol.class().to_owned()),
                fill: "var(--segment-neutral)".to_owned(),
                weight: u32::try_from(count).unwrap_or(u32::MAX),
                value: count.to_string(),
                name: format!("{}: {count} {cards}", symbol.name()),
            }
        })
        .collect();
    rsx! {
        div { class: "chart-block",
            ChartLabel { text: TYPES, hint, aside: aside.map(|text| rsx! { "{text}" }) }
            div { class: "types-line",
                SegmentBar { segments, values: Values::Inside, label: TYPES }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_type_reads_its_name_and_count_and_shows_its_symbol() {
        let html = crate::test_render::render(|| {
            rsx! {
                TypesLine {
                    counts: vec![(TypeSymbol::Land, 31), (TypeSymbol::Sorcery, 1), (TypeSymbol::Other, 0)],
                    aside: "2.1/2.2 average P/T",
                }
            }
        });
        for want in [
            r#"title="Land: 31 cards""#,
            r#"title="Sorcery: 1 card""#,
            r#"class="ms ms-land""#,
            ">2.1/2.2 average P/T</span>",
        ] {
            assert!(html.contains(want), "{want}: {html}");
        }
        assert_eq!(html.matches("home-colors-seg empty").count(), 1, "{html}");
    }
}
