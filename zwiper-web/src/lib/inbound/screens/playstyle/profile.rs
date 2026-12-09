//! Playstyle's profile: the Colors, Summary, Card roles and Oracle tags
//! sections over the suggestions.

use std::collections::HashSet;

use components::hint::HintButton;
use components::{
    BarChart, BarOrientation, ColorBars, ColorsEmpty, DeckFold, RoleTags, SummaryRows, TagTable,
};
use dioxus::prelude::*;
use zwipe_core::http::contracts::suggestions::HttpBuilderProfile;
use zwipe_ui::colors::ColorCounts;
use zwipe_ui::playstyle::{profile_summary, role_bars, role_tags, tag_rows};

use crate::inbound::cards::otag::{OtagDescribe, OtagExamplesOpen};
use crate::inbound::chrome::hint_topic::HintTopic;

const COLORS_TITLE: &str = "Colors";
const SUMMARY_TITLE: &str = "Summary";
const ROLES_TITLE: &str = "Card roles";
const TAGS_TITLE: &str = "Oracle tags";

/// One profile section: a [`DeckFold`] under the deck page's group head, keyed by its title in
/// `folded`. `accessory` sits at the header's end.
#[component]
fn ProfilePanel(
    title: &'static str,
    folded: Signal<HashSet<String>>,
    #[props(default)] accessory: Option<Element>,
    children: Element,
) -> Element {
    rsx! {
        DeckFold { fold_key: title, title, folded, accessory,
            div { class: "web-playstyle-fold-body", {children} }
        }
    }
}

/// What the user builds: Colors, Summary, Card roles (a role chart whose
/// roles reveal their tags) and Oracle tags (the [`TagTable`]), each a fold
/// open on entry. The host draws Summary as its hero on a wide window, so
/// this one hides there.
#[component]
pub fn BuilderProfileSections(
    profile: HttpBuilderProfile,
    folded: Signal<HashSet<String>>,
) -> Element {
    let summary = profile.clone();
    let mut selected_role: Signal<Option<String>> = use_signal(|| None);
    let colors = profile
        .color_map
        .as_ref()
        .map(ColorCounts::from)
        .filter(ColorCounts::has_cards)
        .map(|counts| counts.bars());
    let roles = role_bars(&profile.roles, &profile.tags);
    let tags = tag_rows(&profile.tags, profile.deck_count);
    let profile_tags = profile.tags;
    let describe_tag = try_use_context::<OtagDescribe>().map(|d| d.0);
    let on_examples = try_use_context::<OtagExamplesOpen>().map(|e| e.0);
    let role_reveal = use_callback(move |role: String| {
        let tags = role_tags(&profile_tags, &role);
        rsx! {
            RoleTags { tags, describe_tag, on_examples }
        }
    });
    let toggle_role = use_callback(move |key: String| {
        if selected_role().as_deref() == Some(key.as_str()) {
            selected_role.set(None);
        } else {
            selected_role.set(Some(key));
        }
    });
    rsx! {
        div { class: "web-playstyle-cell web-playstyle-colors",
            ProfilePanel {
                title: COLORS_TITLE,
                folded,
                accessory: rsx! { HintButton { topic: HintTopic::Colors } },
                if let Some(bars) = colors {
                    ColorBars { bars }
                } else {
                    ColorsEmpty {}
                }
            }
        }
        div { class: "web-playstyle-summary-inline",
            ProfileSummary { profile: summary, folded }
        }
        if !roles.is_empty() {
            div { class: "web-playstyle-cell web-playstyle-roles",
                ProfilePanel {
                    title: ROLES_TITLE,
                    folded,
                    accessory: rsx! { HintButton { topic: HintTopic::SuggestionRoleChart } },
                    BarChart {
                        bars: roles,
                        orientation: BarOrientation::Horizontal,
                        on_bar: toggle_role,
                        selected: selected_role(),
                        reveal: role_reveal,
                    }
                }
            }
        }
        if !tags.is_empty() {
            div { class: "web-playstyle-cell web-playstyle-tags",
                ProfilePanel {
                    title: TAGS_TITLE,
                    folded,
                    accessory: rsx! { HintButton { topic: HintTopic::SuggestionTagChart } },
                    TagTable {
                        rows: tags,
                        describe_tag: try_use_context::<OtagDescribe>().map(|d| d.0),
                        on_examples: try_use_context::<OtagExamplesOpen>().map(|e| e.0),
                    }
                }
            }
        }
    }
}

/// The Summary section: the deck count, then the top color set and the top
/// color with their deck counts, a fold in the profile below the breakpoint
/// and Playstyle's hero on a wide window.
#[component]
pub fn ProfileSummary(profile: HttpBuilderProfile, folded: Signal<HashSet<String>>) -> Element {
    let summary = profile_summary(&profile);
    rsx! {
        ProfilePanel { title: SUMMARY_TITLE, folded,
            SummaryRows { summary }
        }
    }
}
