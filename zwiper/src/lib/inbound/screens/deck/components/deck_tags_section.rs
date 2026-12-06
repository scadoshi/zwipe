//! Tag rows for the deck view's collapsible "Tags" section: deck tags, oracle
//! tags, and other tags. Split out of the profile card so the profile stays
//! compact (a deck can carry many oracle tags). Rendered inside a
//! [`CollapsibleSection`](super::collapsible_section::CollapsibleSection).

use dioxus::prelude::*;
use zwipe_core::domain::deck;
use zwipe_core::domain::deck::deck_profile::DeckProfile;

use crate::inbound::components::hint_host::HintTopic;
use crate::inbound::components::info_button::InfoButton;

/// The tag rows (deck tags, oracle tags, other tags), each shown only when
/// non-empty. A stat body like Distributions' and Mana's, so its first row sits
/// under the section's rule as theirs do.
#[component]
pub(crate) fn DeckTagsSection(deck_profile: DeckProfile) -> Element {
    rsx! {
        div { class: "deck-stat-body",
            if !deck_profile.tags.is_empty() {
                div { class: "settings-row info-row-stacked",
                    span { style: "display:flex;align-items:center;gap:var(--space-1);",
                        span { class: "settings-row-label", "Deck tags" }
                        InfoButton { topic: HintTopic::DeckViewDeckTags }
                    }
                    span { class: "info-row-value info-row-tags",
                        for tag in deck_profile.tags.iter() {
                            span { key: "{tag}", class: "stat-chip stat-chip-muted", "{deck::deck_tag_label(tag)}" }
                        }
                    }
                }
            }
            if !deck_profile.oracle_tags.is_empty() {
                div { class: "settings-row info-row-stacked",
                    span { style: "display:flex;align-items:center;gap:var(--space-1);",
                        span { class: "settings-row-label", "Oracle tags" }
                        InfoButton { topic: HintTopic::DeckViewOracleTags }
                    }
                    span { class: "info-row-value info-row-tags",
                        for slug in deck_profile.oracle_tags.iter() {
                            span {
                                key: "{slug}",
                                class: "stat-chip stat-chip-muted",
                                "{slug}"
                            }
                        }
                    }
                }
            }
            if !deck_profile.other_tags.is_empty() {
                div { class: "settings-row info-row-stacked",
                    span { class: "settings-row-label", "Other tags" }
                    span { class: "info-row-value info-row-tags",
                        for tag in deck_profile.other_tags.iter() {
                            span { key: "{tag}", class: "stat-chip stat-chip-muted", "{tag.display_name()}" }
                        }
                    }
                }
            }
        }
    }
}
