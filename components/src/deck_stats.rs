//! A deck page's stat panels' bodies, shared by every client that shows a deck: Budget's prices,
//! the deck's tags, Distributions' charts, Mana's lands and charts, and Draw odds. The host draws
//! each panel's frame (a fold on a wide page, an accordion section on a phone) around them.
//!
//! A body's `?` buttons come from the host through [`StatHints`] in context, by [`StatTopic`], so
//! each client opens its own hints; without it the bodies draw none.

use dioxus::prelude::*;
use zwipe_core::domain::card::oracle_tag;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::deck_metrics::DeckMetrics;
use zwipe_core::domain::deck::deck_tag_label;
use zwipe_ui::colors::ColorCounts;
use zwipe_ui::deck::command_zone::Slot;
use zwipe_ui::deck::profile::DeckInfo;
use zwipe_ui::deck::view::StatsProfile;

use crate::target_bars::{self, EditTargetsButton, TargetBars, TargetBarsGhost, Targets};
use crate::{Chip, ColorChart, DeckCharts, DrawOdds, ManaCurve, ManaFulfillment};

/// What a stat panel's `?` explains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StatTopic {
    /// The deck's own tags.
    DeckTags,
    /// The deck's Oracle tags.
    OracleTags,
    /// The type chart.
    TypeChart,
    /// The card role chart.
    RoleChart,
    /// The Oracle tag chart.
    OracleTagChart,
    /// The mana curve.
    ManaCurve,
    /// The color chart.
    ColorChart,
    /// The mana fulfillment rows.
    ManaFulfillment,
    /// The draw odds.
    DrawOdds,
}

/// The host's `?` buttons for the stat panels: the button that opens a topic's hint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StatHints(pub Callback<StatTopic, Element>);

/// Provides the [`StatHints`] an app with the `?` hints uses: each topic's [`HintButton`](crate::hint::HintButton).
pub fn use_stat_hints() {
    use_context_provider(|| {
        StatHints(Callback::new(|topic: StatTopic| {
            rsx! { crate::hint::HintButton { topic: topic.hint() } }
        }))
    });
}

impl StatTopic {
    /// The hint this topic's `?` opens.
    #[must_use]
    pub fn hint(self) -> zwipe_ui::hint::HintTopic {
        use zwipe_ui::hint::HintTopic;
        match self {
            Self::DeckTags => HintTopic::DeckViewDeckTags,
            Self::OracleTags => HintTopic::DeckViewOracleTags,
            Self::TypeChart => HintTopic::TypeChart,
            Self::RoleChart => HintTopic::RoleChart,
            Self::OracleTagChart => HintTopic::OracleTagChart,
            Self::ManaCurve => HintTopic::ManaCurve,
            Self::ColorChart => HintTopic::ColorChart,
            Self::ManaFulfillment => HintTopic::ManaFulfillment,
            Self::DrawOdds => HintTopic::DrawOdds,
        }
    }
}

/// The `?` for `topic` from the [`StatHints`] in context; nothing without one.
pub(crate) fn hint(topic: StatTopic) -> Element {
    try_use_context::<StatHints>().map_or_else(|| rsx! {}, |hints| hints.0.call(topic))
}

/// A label and its value on one row; a value too wide for the line wraps whole onto the next,
/// on the right edge, as every settings row's value does (the kit's `settings-row-value`).
#[component]
pub fn InfoRow(label: String, value: String) -> Element {
    rsx! {
        div { class: "settings-row",
            span { class: "settings-row-label", "{label}" }
            span { class: "settings-row-value", "{value}" }
        }
    }
}

/// The Profile's rows: name, card count, format, the command zone and power
/// level, and who shares a shared deck.
#[component]
pub fn ProfileRows(info: DeckInfo) -> Element {
    let label = Slot::Commander.label(info.format);
    let commander_name = info.commander.clone().unwrap_or_else(|| "None".to_owned());
    let format = info
        .format
        .map_or_else(|| "None".to_owned(), |f| f.display_name().to_owned());
    rsx! {
        InfoRow { label: "Name", value: info.name.clone() }
        InfoRow { label: "Cards", value: info.cards.to_string() }
        InfoRow { label: "Format", value: format }
        if info.format.is_some_and(|f| f.has_commander()) {
            InfoRow { label, value: commander_name }
        }
        if let Some(name) = info.partner.clone() {
            InfoRow { label: Slot::Partner.label(info.format), value: name }
        }
        if let Some(name) = info.background.clone() {
            InfoRow { label: Slot::Background.label(info.format), value: name }
        }
        if let Some(name) = info.signature_spell.clone() {
            InfoRow { label: Slot::SignatureSpell.label(info.format), value: name }
        }
        if let Some(power) = info.power_level {
            InfoRow { label: "Power level", value: power.display_name() }
        }
    }
}

/// The currency chips in Budget's header, once there are cards to price.
#[component]
pub fn CurrencyChips(mut currency: Signal<PriceCurrency>) -> Element {
    let shown = currency();
    rsx! {
        div { class: "chip-row", style: "margin-bottom:0;",
            for each in PriceCurrency::all().iter().copied() {
                Chip {
                    key: "{each.label()}",
                    selected: shown == each,
                    onclick: move |_| currency.set(each),
                    "{each.label()}"
                }
            }
        }
    }
}

/// Budget's body: the total and average price.
#[component]
pub fn BudgetBody(
    profile: StatsProfile,
    metrics: Option<DeckMetrics>,
    currency: Signal<PriceCurrency>,
) -> Element {
    let shown = currency();
    let (total, average) = match (&metrics, shown) {
        (Some(m), PriceCurrency::Eur) => (m.total_price_eur, m.avg_price_eur),
        (Some(m), PriceCurrency::Tix) => (m.total_price_tix, m.avg_price_tix),
        (Some(m), PriceCurrency::Usd) => (m.total_price_usd, m.avg_price_usd),
        (None, _) => (None, None),
    };
    rsx! {
        div { style: "display:flex;flex-direction:column;",
            InfoRow {
                label: "Total price",
                value: profile.budget_total_line(total, shown, metrics.as_ref().map(|m| &m.usd_eur)),
            }
            if metrics.is_some() {
                InfoRow {
                    label: "Average card price",
                    value: average
                        .map_or_else(
                            || "N/A".to_owned(),
                            |v| shown.format_amount(v),
                        ),
                }
            }
        }
    }
}

/// One stacked tag row: its label (with a `?` when it has one) over chips.
#[component]
fn TagRow(label: String, topic: Option<StatTopic>, chips: Vec<String>) -> Element {
    rsx! {
        div { class: "settings-row info-row-stacked",
            span { style: "display:flex;align-items:center;gap:var(--space-1);",
                span { class: "settings-row-label", "{label}" }
                if let Some(topic) = topic {
                    {hint(topic)}
                }
            }
            span { class: "info-row-value info-row-tags",
                for chip in chips {
                    span { key: "{chip}", class: "stat-chip stat-chip-muted", "{chip}" }
                }
            }
        }
    }
}

/// Tags' body: deck, oracle and other tags, each row only when it has any. A stat body, so
/// its first row sits under the rule as the other panels' first rows do.
#[component]
pub fn TagsBody(profile: StatsProfile) -> Element {
    rsx! {
        div { class: "deck-stat-body",
                if !profile.tags.is_empty() {
                    TagRow {
                        label: "Deck tags",
                        topic: StatTopic::DeckTags,
                        chips: profile.tags.iter().map(|t| deck_tag_label(t)).collect::<Vec<_>>(),
                    }
                }
                if !profile.oracle_tags.is_empty() {
                    TagRow {
                        label: "Oracle tags",
                        topic: StatTopic::OracleTags,
                        chips: profile.oracle_tags.iter().map(|t| oracle_tag::display_name(t)).collect::<Vec<_>>(),
                    }
                }
                if !profile.other_tags.is_empty() {
                    TagRow {
                        label: "Other tags",
                        chips: profile.other_tags.iter().map(|t| t.display_name().to_owned()).collect::<Vec<_>>(),
                    }
                }
        }
    }
}

/// The metrics with a card to chart, if any.
#[must_use]
pub fn charted(metrics: Option<&DeckMetrics>) -> Option<DeckMetrics> {
    metrics
        .filter(|m| m.land_count > 0 || m.nonland_count > 0)
        .cloned()
}

/// Distributions' body: the average P/T and the type and role charts. `describe_tag` and
/// `on_examples` are the host's Oracle tag lookups, handed to the charts.
#[component]
pub fn DistributionsBody(
    metrics: DeckMetrics,
    #[props(default)] describe_tag: Option<Callback<String, Option<String>>>,
    #[props(default)] on_examples: Option<Callback<String>>,
) -> Element {
    let average_pt = (metrics.avg_power.is_some() || metrics.avg_toughness.is_some()).then(|| {
        let one = |v: Option<f64>| v.map_or_else(|| "-".to_owned(), |v| format!("{v:.1}"));
        format!(
            "{} / {}",
            one(metrics.avg_power),
            one(metrics.avg_toughness)
        )
    });
    rsx! {
        div { class: "deck-stat-body",
            if let Some(value) = average_pt {
                div { class: "settings-row",
                    span { class: "settings-row-label", "Average P/T" }
                    span { class: "settings-row-value", style: "white-space:nowrap;", "{value}" }
                }
            }
            DeckCharts {
                type_bars: metrics.type_bars(),
                category_bars: metrics.card_role_bars(),
                oracle_tag_bars: metrics.oracle_tag_bars(),
                role_tags: metrics.card_role_tags.clone(),
                describe_tag,
                on_examples,
                type_hint: hint(StatTopic::TypeChart),
                role_hint: hint(StatTopic::RoleChart),
                oracle_tag_hint: hint(StatTopic::OracleTagChart),
            }
        }
    }
}

/// Mana's body: `lands` as a row when the page has no Targets panel to count them, and with a
/// card to chart the average mana value, the curve, the colors and the fulfillment.
#[component]
pub fn ManaBody(charts: Option<DeckMetrics>, lands: Option<String>) -> Element {
    rsx! {
        div { class: "deck-stat-body",
            if let Some(lands) = lands {
                InfoRow { label: "Lands", value: lands }
            }
            if let Some(m) = charts {
                InfoRow { label: "Average mana value", value: format!("{:.1}", m.avg_cmc) }
                ManaCurve {
                    mana_curve_bars: m.mana_curve_bars(),
                    hint: hint(StatTopic::ManaCurve),
                }
                ColorChart {
                    bars: ColorCounts::from(&m).bars(),
                    hint: hint(StatTopic::ColorChart),
                }
                ManaFulfillment {
                    rows: m.mana_balance_rows(),
                    hint: hint(StatTopic::ManaFulfillment),
                }
            }
        }
    }
}

/// The draw odds with ← and → stepping the turn while one of its `-` and `+` buttons has focus.
#[component]
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "keyboard_types::Key is a foreign enum of every key; only the keys handled act"
)]
pub fn DrawOddsStepper(
    metrics: DeckMetrics,
    #[props(default)] describe_tag: Option<Callback<String, Option<String>>>,
    #[props(default)] on_examples: Option<Callback<String>>,
) -> Element {
    let (deck_size, buckets) = metrics.draw_odds_buckets();
    rsx! {
        div {
            id: "web-draw-odds",
            class: "deck-stat-body",
            onkeydown: move |event: Event<KeyboardData>| {
                let at = match event.key() {
                    Key::ArrowLeft => 0,
                    Key::ArrowRight => 1,
                    _ => return,
                };
                event.prevent_default();
                document::eval(&format!(
                    "document.querySelectorAll('#web-draw-odds .stepper-btn')[{at}]?.click()"
                ));
            },
            DrawOdds { deck_size, buckets, role_tags: Some(metrics.card_role_tags.clone()), describe_tag, on_examples }
        }
    }
}

/// The `?` for the Draw odds panel's header, from the [`StatHints`] in context.
#[must_use]
pub fn draw_odds_hint() -> Option<Element> {
    try_use_context::<StatHints>().map(|hints| hints.0.call(StatTopic::DrawOdds))
}

/// The stat folds shut on a first visit: none, every panel opens expanded.
#[must_use]
pub fn first_folded() -> std::collections::HashSet<String> {
    std::collections::HashSet::new()
}

/// A deck's stat folds, in one order at every width and on every client: Targets, Mana,
/// Distributions and Draw odds, then the host's `profile` fold, then Budget (with its currency chips once
/// there are cards) and Tags, each shown when it has something to show. `stats` and `metrics`
/// are `None` until they load; while `loading`, what has not landed draws as ghosts in its
/// place, open or shut as `folded` holds it.
#[component]
pub fn DeckStats(
    stats: Option<StatsProfile>,
    metrics: Option<DeckMetrics>,
    land_target: Option<i32>,
    /// The Targets panel, whose first row takes the lands from Mana.
    #[props(default)]
    targets: Targets,
    /// Opens the Card targets drawer from the pencil beside Targets.
    #[props(default)]
    on_edit_targets: Option<EventHandler<()>>,
    currency: Signal<PriceCurrency>,
    folded: Signal<std::collections::HashSet<String>>,
    #[props(default)] describe_tag: Option<Callback<String, Option<String>>>,
    #[props(default)] on_examples: Option<Callback<String>>,
    #[props(default)] loading: bool,
    /// The deck's Profile fold, which sits after Draw odds and before Budget.
    #[props(default)]
    profile: Option<Element>,
) -> Element {
    let charts = charted(metrics.as_ref());
    let has_cards = metrics.is_some();
    let land_count = metrics.as_ref().map_or(0, |m| m.land_count);
    let ghost = loading && !has_cards;
    let shut = |key: &str| folded.read().contains(key);
    let lands = (targets == Targets::Hidden).then(|| match land_target {
        Some(target) => format!("{land_count} / {target}"),
        None => land_count.to_string(),
    });
    let has_mana = charts.is_some() || (lands.is_some() && land_target.is_some());
    let mana = (!ghost && has_mana).then(|| {
        let charts = charts.clone();
        rsx! {
            crate::DeckFold { fold_key: "Mana", title: "Mana", folded,
                ManaBody { charts, lands }
            }
        }
    });
    let ghosts = [("Mana", 4), ("Distributions", 13), ("Draw odds", 9)];
    let targets = match targets {
        Targets::Hidden => None,
        Targets::Loaded(bars) if !ghost => Some(rsx! {
            crate::DeckFold {
                fold_key: target_bars::TITLE,
                title: target_bars::TITLE,
                folded,
                accessory: on_edit_targets.map(|onclick| rsx! { EditTargetsButton { onclick } }),
                TargetBars { bars }
            }
        }),
        Targets::Loading | Targets::Loaded(_) => Some(rsx! {
            crate::DeckFoldGhost {
                chars: 7,
                folded: shut(target_bars::TITLE),
                accessory: rsx! { span { class: "btn-action btn-icon heading-edit ghost-box" } },
                TargetBarsGhost {}
            }
        }),
    };
    rsx! {
        {targets}
        {mana}
        if let Some(m) = charts.clone() {
            crate::DeckFold { fold_key: "Distributions", title: "Distributions", folded,
                DistributionsBody { metrics: m, describe_tag, on_examples }
            }
        }
        if let Some(m) = charts {
            crate::DeckFold { fold_key: "Draw odds", title: "Draw odds", folded, accessory: draw_odds_hint(),
                DrawOddsStepper { metrics: m, describe_tag, on_examples }
            }
        }
        if ghost {
            for (key, chars) in ghosts {
                crate::DeckFoldGhost { key: "{key}", chars, hint: key == "Draw odds", folded: shut(key) }
            }
        }
        {profile}
        if ghost {
            crate::deck_fold_ghost::BudgetGhost { folded: shut("Budget") }
        }
        if let Some(p) = stats {
            if p.has_budget(has_cards) && !ghost {
                crate::DeckFold {
                    fold_key: "Budget",
                    title: "Budget",
                    folded,
                    accessory: has_cards.then(|| rsx! { CurrencyChips { currency } }),
                    BudgetBody { profile: p.clone(), metrics, currency }
                }
            }
            if p.tag_count() > 0 {
                crate::DeckFold { fold_key: "Tags", title: "Tags", folded,
                    TagsBody { profile: p }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_first_visit_opens_every_panel() {
        assert!(first_folded().is_empty());
    }

    /// The value is the kit's settings value, so a wrapped one keeps to the right edge.
    #[test]
    fn an_info_row_value_is_a_settings_value() {
        let mut dom = VirtualDom::new(|| {
            rsx! { InfoRow { label: "Average card price".to_owned(), value: "$4.75".to_owned() } }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains(r#"<span class="settings-row-value">$4.75</span>"#),
            "{html}"
        );
    }
}
