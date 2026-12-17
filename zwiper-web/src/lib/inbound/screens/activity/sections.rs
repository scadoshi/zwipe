//! Activity's parts: the totals, the rates per card role and per oracle
//! tag, the cards the user keeps passing on, and the year's heatmap. Every
//! number comes from zwipe-ui's `activity`; this module draws it.

use components::hint::HintButton;
use components::{
    ActivityHeatmap, BarChart, LabelCase, OtagDef, OutcomeTable, PlainSection, RoleTags,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::http::contracts::suggestions::{HttpActivity, HttpHardPass, HttpSwipeOutcomes};
use zwipe_ui::activity::{self, NO_TAG_STANDS_OUT, PASSES_EMPTY, ROLES_EMPTY, TAGS_EMPTY};
use zwipe_ui::hint::HintTopic;
use zwipe_ui::screens::activity::{PASSES_TITLE, ROLE_COLUMN, Section, TAG_COLUMN};

use crate::inbound::cards::card_row::CardRow;
use crate::inbound::cards::otag::{OtagDescribe, OtagExamplesOpen};

/// The Totals columns, under the counts with no heading of their own, left
/// out before any swipe came to anything.
#[component]
pub fn ActivityTotals(outcomes: HttpSwipeOutcomes) -> Element {
    rsx! {
        if activity::has_outcomes(&outcomes) {
            div { class: "row-enter",
                BarChart { label: zwipe_ui::screens::activity::TOTALS, bars: activity::outcome_bars(&outcomes), label_case: LabelCase::AsIs }
            }
        }
    }
}

/// The year's heatmap under its heading, the page's last section, left out
/// with no day to show.
#[component]
pub fn ActivityYear(activity: HttpActivity) -> Element {
    rsx! {
        if !activity.days.is_empty() {
            PlainSection { title: Section::Year.title(), class: "row-enter",
                div { class: "web-activity-heat",
                    ActivityHeatmap {
                        layout: activity::heat_layout(activity.through, &activity.days),
                        rest: activity::year_tags(&activity.days).to_vec(),
                        label: activity::year_line(&activity.days),
                    }
                }
            }
        }
    }
}

/// Card roles and Oracle tags, side by side on a wide window: a table each,
/// a row's dealt cards split by outcome beside its removed share. A role
/// reveals the tags swiped under it and a tag its description. Both stay
/// with nothing to show, with a line saying what fills them.
#[component]
pub fn ActivityRates(activity: HttpActivity) -> Element {
    let role_rows = activity::role_rows(&activity.roles, &activity.tags);
    let tag_rows = activity::tag_rows(&activity.tags);
    let tag_empty = if activity.tags.is_empty() {
        TAGS_EMPTY
    } else {
        NO_TAG_STANDS_OUT
    };
    let swipe_tags = activity.tags;
    let describe_tag = try_use_context::<OtagDescribe>().map(|d| d.0);
    let on_examples = try_use_context::<OtagExamplesOpen>().map(|e| e.0);
    let role_reveal = use_callback(move |role: String| {
        let tags = activity::tags_under(&role, &swipe_tags);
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
        div { class: "web-columns",
            div { class: "web-column",
                PlainSection {
                    title: Section::Roles.title(),
                    class: "row-enter",
                    hint: rsx! { HintButton { topic: HintTopic::RoleRates } },
                    if role_rows.is_empty() {
                        div { class: "activity-total",
                            span { class: "chip-note", "{ROLES_EMPTY}" }
                        }
                    } else {
                        OutcomeTable { name: ROLE_COLUMN, rows: role_rows, reveal: role_reveal }
                    }
                }
            }
            div { class: "web-column",
                PlainSection {
                    title: Section::Tags.title(),
                    class: "row-enter",
                    hint: rsx! { HintButton { topic: HintTopic::TagRates } },
                    if tag_rows.is_empty() {
                        div { class: "activity-total",
                            span { class: "chip-note", "{tag_empty}" }
                        }
                    } else {
                        OutcomeTable { name: TAG_COLUMN, rows: tag_rows, reveal: tag_reveal }
                    }
                }
            }
        }
    }
}

/// One hard pass: its skips as a tag where a deck list puts copies and,
/// when open, the commanders it was skipped under.
#[component]
fn HardPassRow(pass: HttpHardPass, expanded_card: Signal<Option<Uuid>>) -> Element {
    let skips = activity::counted(pass.skipped, "skip", "skips");
    rsx! {
        CardRow {
            card: pass.card,
            qty: i32::try_from(pass.skipped).unwrap_or(i32::MAX),
            qty_tags: vec![skips],
            expanded_card,
            footer: skipped_under(pass.commanders),
        }
    }
}

/// The commanders a card was skipped under, as chips after a label; nothing
/// without any.
fn skipped_under(commanders: Vec<String>) -> Element {
    rsx! {
        if !commanders.is_empty() {
            div { class: "keyword-chips",
                span { class: "chip-row-label", "Skipped under" }
                for name in commanders {
                    span { key: "{name}", class: "stat-chip stat-chip-muted", "{name}" }
                }
            }
        }
    }
}

/// The cards the user keeps passing on, in the server's order (most skipped
/// against other players first). Without any, the header over a line saying
/// what fills it.
#[component]
pub fn HardPassesPanel(passes: Vec<HttpHardPass>, expanded_card: Signal<Option<Uuid>>) -> Element {
    rsx! {
        PlainSection {
            title: PASSES_TITLE,
            class: "row-enter maybeboard-list",
            hint: rsx! {
                HintButton { topic: HintTopic::HardPasses }
            },
            if passes.is_empty() {
                div { class: "activity-total activity-total-group",
                    span { class: "chip-note", "{PASSES_EMPTY}" }
                }
            }
            for pass in passes {
                HardPassRow { key: "{pass.card.scryfall_data.id}", pass, expanded_card }
            }
        }
    }
}
