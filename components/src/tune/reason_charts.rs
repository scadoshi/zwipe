//! The charts a cut's reason points at, drawn by the Profile's own components.

use dioxus::prelude::*;
use zwipe_core::domain::deck::deck_metrics::DeckMetrics;
use zwipe_core::http::contracts::tune::TuneChart;
use zwipe_ui::deck::targets::TargetBar;

use crate::charts::{DeckCharts, ManaCurve};
use crate::deck_stats::{InfoRow, StatTopic, hint};
use crate::target_bars::TargetBars;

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
                    TuneChart::ManaCurve => rsx! {
                        ManaCurve { mana_curve_bars: metrics.mana_curve_bars(), hint: hint(StatTopic::ManaCurve) }
                    },
                    TuneChart::AverageManaValue => rsx! {
                        InfoRow { label: "Average mana value", value: format!("{:.1}", metrics.avg_cmc) }
                    },
                    TuneChart::Types => rsx! {
                        DeckCharts {
                            type_bars: metrics.type_bars(),
                            category_bars: None,
                            type_hint: hint(StatTopic::TypeChart),
                            role_hint: None,
                        }
                    },
                    TuneChart::CardRoles => rsx! {
                        DeckCharts {
                            type_bars: None,
                            category_bars: metrics.card_role_bars(),
                            type_hint: None,
                            role_hint: hint(StatTopic::RoleChart),
                        }
                    },
                    TuneChart::CardTargets => rsx! {
                        if let Some(bars) = targets.clone() {
                            TargetBars { bars }
                        }
                    },
                }
            }
        }
    }
}
