//! The Activity screen's parts: what the user's swipes came to, their rates
//! per card role and oracle tag, the cards they keep passing on, and a
//! heatmap of their swipes and searches over the last year. Each but the
//! totals is a plain heading over a body that is always shown, the hard
//! passes as a card group in Staples' grammar. Every number and line comes from the screen's model and
//! `zwipe_ui::activity`; this module draws them.

use components::hint::HintButton;
use components::{
    ActivityHeatmap, BarChart, LabelCase, OtagDef, OutcomeTable, PlainSection, RoleTags,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_core::http::contracts::suggestions::HttpHardPass;
use zwipe_ui::hint::HintTopic;
use zwipe_ui::screens::activity::{self as model, Rates, Section, State};

use crate::inbound::screens::deck::card::components::card_row::{
    CardRow, OtagDescribe, OtagExamplesOpen,
};

/// The top of the screen under the counts, each part always open: what the
/// user's swipes came to as columns, with no heading of their own; Card
/// roles, a table whose rows split each role's dealt cards by outcome beside
/// its removed share, its chips revealing the oracle tags swiped under each;
/// and Oracle tags, the same table of the tags that stand out most from
/// other players, each revealing its description. Totals is left out when
/// it has nothing to show; Card roles and Oracle tags stay, with a line
/// saying what fills them.
#[component]
pub(crate) fn ActivitySections(model: Signal<State>) -> Element {
    let state = model.read();
    let shows_totals = state.shows_totals();
    let totals = state.totals();
    let role_rates = state.role_rates();
    let tag_rates = state.tag_rates();
    drop(state);
    let describe_tag = try_use_context::<OtagDescribe>().map(|d| d.0);
    let on_examples = try_use_context::<OtagExamplesOpen>().map(|e| e.0);
    let role_reveal = use_callback(move |role: String| {
        let tags = model.peek().tags_under(&role);
        rsx! {
            RoleTags { tags, describe_tag, on_examples }
        }
    });
    let tag_reveal = use_callback(move |slug: String| {
        rsx! {
            OtagDef { slug, describe_tag, on_examples }
        }
    });
    rsx! {
        if shows_totals {
            div { class: "row-enter",
                BarChart { label: model::TOTALS, bars: totals, label_case: LabelCase::AsIs }
            }
        }
        PlainSection {
            title: Section::Roles.title(),
            class: "row-enter",
            hint: rsx! {
                HintButton { topic: HintTopic::RoleRates }
            },
            {rates_body(model::ROLE_COLUMN, role_rates, role_reveal)}
        }
        PlainSection {
            title: Section::Tags.title(),
            class: "row-enter",
            hint: rsx! {
                HintButton { topic: HintTopic::TagRates }
            },
            {rates_body(model::TAG_COLUMN, tag_rates, tag_reveal)}
        }
    }
}

/// A rates section's body: its table, the first column named `name`, or the
/// line standing in for it.
fn rates_body(name: &'static str, rates: Rates, reveal: Callback<String, Element>) -> Element {
    match rates {
        Rates::Empty(line) => rsx! {
            div { class: "activity-total",
                span { class: "chip-note", "{line}" }
            }
        },
        Rates::Charted(rows) => rsx! {
            OutcomeTable { name, rows, reveal }
        },
    }
}

/// The year's heatmap under its heading, the screen's last section, opening
/// on the current week. Left out with no day to show.
#[component]
pub(crate) fn ActivityYear(model: Signal<State>) -> Element {
    let state = model.read();
    let heat = state.heat();
    let year_tags = state.year_tags().to_vec();
    let year_line = state.year_line();
    drop(state);
    rsx! {
        if let Some(layout) = heat {
            PlainSection { title: Section::Year.title(), class: "row-enter",
                ActivityHeatmap {
                    layout,
                    rest: year_tags,
                    label: year_line,
                }
            }
        }
    }
}

/// One hard pass: the shared expandable card row with its skips as a tag
/// where a deck list puts copies and, when expanded, the commanders it was
/// skipped under as chips under a "Skipped under" label, in the Card roles
/// label's grammar. No actions beyond the row's own Printing.
#[component]
fn HardPassRow(
    pass: HttpHardPass,
    expanded_card: Signal<Option<Uuid>>,
    preview_card: Signal<Option<(ScryfallData, usize)>>,
    on_printing: EventHandler<Card>,
) -> Element {
    let skips = model::skips(&pass);
    let commanders = pass.commanders;
    rsx! {
        CardRow {
            card: pass.card,
            qty: i32::try_from(pass.skipped).unwrap_or(i32::MAX),
            qty_tags: vec![skips],
            expanded_card,
            preview_card,
            on_printing: move |c: Card| on_printing.call(c),
            footer: rsx! {
                if !commanders.is_empty() {
                    div { class: "keyword-chips",
                        span { class: "chip-row-label", {model::SKIPPED_UNDER} }
                        for name in commanders {
                            span { key: "{name}", class: "stat-chip stat-chip-muted", "{name}" }
                        }
                    }
                }
            },
        }
    }
}

/// The cards the user keeps passing on, as [`HardPassRow`]s in a group
/// headed like Staples', in the server's order: most skipped against other
/// players first. Without any, the header over a line saying what fills it.
#[component]
pub(crate) fn HardPassesPanel(
    passes: Vec<HttpHardPass>,
    line: Option<&'static str>,
    expanded_card: Signal<Option<Uuid>>,
    preview_card: Signal<Option<(ScryfallData, usize)>>,
    on_printing: EventHandler<Card>,
) -> Element {
    rsx! {
        PlainSection {
            title: model::PASSES_TITLE,
            class: "row-enter maybeboard-list",
            hint: rsx! {
                HintButton { topic: HintTopic::HardPasses }
            },
            if let Some(line) = line {
                div { class: "activity-total activity-total-group",
                    span { class: "chip-note", "{line}" }
                }
            }
            for pass in passes {
                HardPassRow {
                    key: "{pass.card.scryfall_data.id}",
                    pass,
                    expanded_card,
                    preview_card,
                    on_printing,
                }
            }
        }
    }
}
