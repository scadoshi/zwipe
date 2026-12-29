//! The charts a cut's reason points at, drawn by the Profile's own components.

use dioxus::prelude::*;
use zwipe_core::domain::deck::deck_metrics::DeckMetrics;
use zwipe_core::http::contracts::tune::TuneChart;
use zwipe_ui::deck::targets::TargetBar;
use zwipe_ui::deck::type_symbol::TypeSymbol;

use crate::charts::{ChartLabel, ManaCurve};
use crate::deck_stats::{self, StatTopic, hint};
use crate::role_odds::RoleOdds;
use crate::target_bars::{self, TargetBars};
use crate::types_line::TypesLine;

/// What the modal draws for one named chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drawn {
    /// The mana curve, whose heading holds the average mana value.
    ManaCurve,
    /// The types' line.
    Types,
    /// The card roles with their draw odds.
    CardRoles,
    /// The target bars.
    CardTargets,
}

impl From<TuneChart> for Drawn {
    fn from(chart: TuneChart) -> Self {
        match chart {
            TuneChart::ManaCurve | TuneChart::AverageManaValue => Self::ManaCurve,
            TuneChart::Types => Self::Types,
            TuneChart::CardRoles => Self::CardRoles,
            TuneChart::CardTargets => Self::CardTargets,
        }
    }
}

/// `charts` as the modal draws them, in that order: the curve once when both it and its
/// average are named.
fn drawn(charts: &[TuneChart]) -> Vec<Drawn> {
    let mut out: Vec<Drawn> = Vec::with_capacity(charts.len());
    for chart in charts {
        let each = Drawn::from(*chart);
        if !out.contains(&each) {
            out.push(each);
        }
    }
    out
}

/// The charts `charts` names, in that order, from the deck's `metrics`: each is the component
/// the Profile draws it with, styled by nothing but its own sheet. The average mana value is the
/// mana curve's, beside its heading. Card targets draw only with `targets`, the deck's target bars.
#[component]
pub fn ReasonCharts(
    charts: Vec<TuneChart>,
    metrics: DeckMetrics,
    targets: Option<Vec<TargetBar>>,
) -> Element {
    rsx! {
        for chart in drawn(&charts) {
            div { key: "{chart:?}",
                match chart {
                    Drawn::ManaCurve => rsx! {
                        ManaCurve {
                            mana_curve_bars: metrics.mana_curve_bars(),
                            average: metrics.avg_cmc,
                            hint: hint(StatTopic::ManaCurve),
                        }
                    },
                    Drawn::Types => rsx! {
                        TypesLine {
                            counts: TypeSymbol::counts(&metrics),
                            hint: hint(StatTopic::TypeChart),
                            aside: deck_stats::average_pt(&metrics),
                        }
                    },
                    Drawn::CardRoles => rsx! {
                        RoleOdds { metrics: metrics.clone(), hint: hint(StatTopic::RoleChart) }
                    },
                    Drawn::CardTargets => rsx! {
                        if let Some(bars) = targets.clone() {
                            div { class: "chart-block",
                                ChartLabel { text: target_bars::TITLE, hint: None }
                            }
                            TargetBars { bars }
                        }
                    },
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use zwipe_ui::deck::form::CardTarget;

    use super::*;

    #[test]
    fn the_target_bars_stand_under_the_profile_s_title_for_them() {
        fn app() -> Element {
            let bars = vec![TargetBar {
                target: CardTarget::ALL[0],
                off: false,
                count: 3,
                goal: Some(10),
            }];
            rsx! {
                ReasonCharts {
                    charts: vec![TuneChart::CardTargets],
                    metrics: DeckMetrics::from_entries_and_command_zone(&[], &[]),
                    targets: Some(bars),
                }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let title = format!(r#"<h3 class="chart-title">{}</h3>"#, target_bars::TITLE);
        let at = html.find(&title);
        assert!(at.is_some(), "{html}");
        assert!(at < html.find("target-bars"), "{html}");
    }

    #[test]
    fn the_average_mana_value_is_the_curve_s_and_the_curve_draws_once() {
        let both = [
            TuneChart::AverageManaValue,
            TuneChart::Types,
            TuneChart::ManaCurve,
        ];
        assert_eq!(drawn(&both), [Drawn::ManaCurve, Drawn::Types]);
        assert_eq!(drawn(&[TuneChart::AverageManaValue]), [Drawn::ManaCurve]);
    }
}
