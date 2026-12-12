//! Playstyle's profile: the Colors, Summary, Card roles and Oracle tags
//! sections over the suggestions.

use components::hint::HintButton;
use components::{ColorBars, ColorsEmpty, PlainSection, RoleTable, SummaryRows, TagTable};
use dioxus::prelude::*;
use zwipe_core::http::contracts::suggestions::HttpBuilderProfile;
use zwipe_ui::colors::ColorCounts;
use zwipe_ui::hint::HintTopic;
use zwipe_ui::playstyle::{profile_summary, role_columns, role_rows, role_tags, tag_rows};
use zwipe_ui::screens::playstyle::Section;

use crate::inbound::cards::otag::{OtagDescribe, OtagExamplesOpen};

/// One profile section: a [`PlainSection`] titled `title`, with `hint` (its `?`) after the
/// title.
#[component]
fn ProfilePanel(
    title: &'static str,
    #[props(default)] hint: Option<Element>,
    children: Element,
) -> Element {
    rsx! {
        PlainSection { title, hint,
            div { class: "web-playstyle-section-body", {children} }
        }
    }
}

/// What the user builds: Colors, Summary, Card roles (the [`RoleTable`],
/// whose roles reveal their tags) and Oracle tags (the [`TagTable`]), each
/// always open. The host draws Summary as its hero on a wide window, so this one
/// hides there.
#[component]
pub fn BuilderProfileSections(profile: HttpBuilderProfile) -> Element {
    let summary = profile.clone();
    let colors = profile
        .color_map
        .as_ref()
        .map(ColorCounts::from)
        .filter(ColorCounts::has_cards)
        .map(|counts| counts.bars());
    let roles = role_rows(&profile.roles, &profile.tags);
    let columns = role_columns(&profile.roles);
    let tags = tag_rows(&profile.tags, profile.deck_count);
    let profile_tags = profile.tags;
    let describe_tag = try_use_context::<OtagDescribe>().map(|d| d.0);
    let on_examples = try_use_context::<OtagExamplesOpen>().map(|e| e.0);
    let tags_of_role = use_callback(move |role: String| role_tags(&profile_tags, &role));
    rsx! {
        div { class: "web-playstyle-cell web-playstyle-colors",
            ProfilePanel {
                title: Section::Colors.title(),
                hint: rsx! { HintButton { topic: HintTopic::Colors } },
                if let Some(bars) = colors {
                    ColorBars { bars }
                } else {
                    ColorsEmpty {}
                }
            }
        }
        div { class: "web-playstyle-summary-inline",
            ProfileSummary { profile: summary }
        }
        if !roles.is_empty() {
            div { class: "web-playstyle-cell web-playstyle-roles",
                ProfilePanel {
                    title: Section::Roles.title(),
                    hint: rsx! { HintButton { topic: HintTopic::SuggestionRoleChart } },
                    RoleTable {
                        rows: roles,
                        columns,
                        role_tags: tags_of_role,
                        describe_tag,
                        on_examples,
                    }
                }
            }
        }
        if !tags.is_empty() {
            div { class: "web-playstyle-cell web-playstyle-tags",
                ProfilePanel {
                    title: Section::Tags.title(),
                    hint: rsx! { HintButton { topic: HintTopic::SuggestionTagChart } },
                    TagTable {
                        rows: tags,
                        describe_tag,
                        on_examples,
                    }
                }
            }
        }
    }
}

/// The Summary section: the deck count, then the top color set and the top
/// color with their deck counts, in the profile below the breakpoint and
/// Playstyle's hero on a wide window.
#[component]
pub fn ProfileSummary(profile: HttpBuilderProfile) -> Element {
    let summary = profile_summary(&profile);
    rsx! {
        ProfilePanel { title: Section::Summary.title(),
            SummaryRows { summary }
        }
    }
}
