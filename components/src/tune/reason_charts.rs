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

/// The charts `charts` names, in that order, from the deck's `metrics`: each is the component
/// the Profile draws it with. Card targets draw only with `targets`, the deck's target bars.
#[component]
pub fn ReasonCharts(
    charts: Vec<TuneChart>,
    metrics: DeckMetrics,
    targets: Option<Vec<TargetBar>>,
) -> Element {
    rsx! {
        for chart in charts {
            div { key: "{chart:?}", class: "reason-chart",
                match chart {
                    TuneChart::ManaCurve | TuneChart::AverageManaValue => rsx! {
                        ManaCurve {
                            mana_curve_bars: metrics.mana_curve_bars(),
                            average: metrics.avg_cmc,
                            hint: hint(StatTopic::ManaCurve),
                        }
                    },
                    TuneChart::Types => rsx! {
                        TypesLine {
                            counts: TypeSymbol::counts(&metrics),
                            hint: hint(StatTopic::TypeChart),
                            aside: deck_stats::average_pt(&metrics),
                        }
                    },
                    TuneChart::CardRoles => rsx! {
                        RoleOdds { metrics: metrics.clone(), hint: hint(StatTopic::RoleChart) }
                    },
                    TuneChart::CardTargets => rsx! {
                        if let Some(bars) = targets.clone() {
                            div { class: "color-chart",
                                ChartLabel { text: target_bars::TITLE, hint: None }
                                TargetBars { bars }
                            }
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
}
