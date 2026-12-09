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
use crate::inbound::chrome::section::CollapsibleSection;

/// The Colors section's title, the one open on entry.
pub(crate) const COLORS_TITLE: &str = "Colors";
const SUMMARY_TITLE: &str = "Summary";
const ROLES_TITLE: &str = "Card roles";
const TAGS_TITLE: &str = "Oracle tags";

/// One profile section: a [`DeckFold`] keyed by its title when `folds` is
/// given (a wide window), else a section of the accordion over
/// `open_section`. `accessory` sits at the header's right end.
#[component]
fn ProfilePanel(
    title: &'static str,
    open_section: Signal<Option<String>>,
    folds: Option<Signal<HashSet<String>>>,
    #[props(default)] accessory: Option<Element>,
    children: Element,
) -> Element {
    if let Some(folded) = folds {
        rsx! {
            DeckFold { fold_key: title, title, folded, accessory,
                div { class: "web-playstyle-fold-body", {children} }
            }
        }
    } else {
        rsx! {
            CollapsibleSection { title, open_section, header_accessory: accessory, {children} }
        }
    }
}

/// What the user builds: Colors, Summary, Card roles (a role chart whose
/// roles reveal their tags) and Oracle tags (the [`TagTable`]). With `folds`
/// (a wide window) each is a fold, all open on entry; without, they are one
/// accordion with Colors open. The host draws Summary as its hero on a wide
/// window, so this one hides there.
#[component]
pub fn BuilderProfileSections(
    profile: HttpBuilderProfile,
    folds: Option<Signal<HashSet<String>>>,
) -> Element {
    let summary = profile.clone();
    let mut selected_role: Signal<Option<String>> = use_signal(|| None);
    let colors = profile
        .color_map
        .as_ref()
        .map(ColorCounts::from)
        .filter(ColorCounts::has_cards)
        .map(|counts| counts.bars());
    let open_section: Signal<Option<String>> = use_signal(|| Some(COLORS_TITLE.to_string()));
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
                open_section,
                folds,
                accessory: rsx! { HintButton { topic: HintTopic::Colors } },
                if let Some(bars) = colors {
                    ColorBars { bars }
                } else {
                    ColorsEmpty {}
                }
            }
        }
        div { class: "web-playstyle-summary-inline",
            ProfileSummary { profile: summary, open_section, folds }
        }
        if !roles.is_empty() {
            div { class: "web-playstyle-cell web-playstyle-roles",
                ProfilePanel {
                    title: ROLES_TITLE,
                    open_section,
                    folds,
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
                    open_section,
                    folds,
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
/// color with their deck counts. In the profile accordion below the
/// breakpoint, and Playstyle's hero on a wide window, a fold there through
/// `folds`.
#[component]
pub fn ProfileSummary(
    profile: HttpBuilderProfile,
    open_section: Signal<Option<String>>,
    folds: Option<Signal<HashSet<String>>>,
) -> Element {
    let summary = profile_summary(&profile);
    rsx! {
        ProfilePanel { title: SUMMARY_TITLE, open_section, folds,
            SummaryRows { summary }
        }
    }
}
