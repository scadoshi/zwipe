//! Full-screen tag picker.
//!
//! Rendered as a sibling overlay above the create/edit form and toggled by
//! `open`: it stays mounted while closed so the search query and scroll
//! position persist. Every [`DeckTag`] shows as a chip in alphabetical order;
//! tapping one toggles selection and reveals its definition in the bar pinned
//! at the top, so users learn what a tag does while picking it. The search box
//! filters the grid by name for quick jumps.

use components::hint::ContentHintDialog;
use components::{
    Chip, DockAction, PickerChoice, PickerSearch, ScreenTitle, icons, use_overlay_back_action,
    use_picker_search,
};
use dioxus::prelude::*;
use zwipe_core::domain::deck::{DeckTagView, MAX_DECK_TAGS};
use zwipe_ui::deck::pickers::{self, Picker};

use crate::inbound::components::held_open;
use crate::inbound::components::screen_header::ScreenHeader;

/// In-place tag picker, up while `open`, over the server-delivered `catalog` (`GET /api/deck/tags`), so a new deck tag is selectable without a client release. `selected` holds the deck's tag slugs; a chip tap goes to `on_toggle` and the × to `on_clear`. The dock's checkmark (`on_save`) stays off while `unchanged`; the header's back arrow and the OS back gesture go to `on_back`: the form puts back the tags it opened on, asking first (`asking`) when that throws a pick away.
#[component]
pub(crate) fn TagSelect(
    open: ReadSignal<bool>,
    /// Whether the form is asking before this picker's Back throws its picks away.
    asking: ReadSignal<bool>,
    selected: Vec<String>,
    catalog: Vec<DeckTagView>,
    unchanged: bool,
    on_toggle: EventHandler<String>,
    on_clear: EventHandler<()>,
    on_save: EventHandler<()>,
    on_back: EventHandler<()>,
) -> Element {
    let mut query = use_picker_search(open);
    let mut focused = use_signal(|| Option::<DeckTagView>::None);
    // Each opening starts the bar on its hint, not the last chip tapped.
    use_effect(move || {
        if open() {
            focused.set(None);
        }
    });
    let mut hint_open = use_signal(|| false);

    // OS back gesture closes this picker before the router sees it, and maps to
    // Back rather than Save, the same as the header's back arrow.
    let back = use_callback(move |(): ()| on_back.call(()));
    // Off the stack while the form asks about discarding, so Keep puts it back on top.
    let listening = use_memo(move || open() && !asking());
    let layer = use_overlay_back_action(listening.into(), back);

    let backdrop = held_open::use_held_open(open);
    let screen_class = if open() {
        "screen swipe-select-screen show"
    } else {
        "screen swipe-select-screen"
    };

    let results: Vec<DeckTagView> = if open() {
        pickers::deck_tags_matching(&catalog, &query())
            .into_iter()
            .cloned()
            .collect()
    } else {
        Vec::new()
    };
    let target = pickers::deck_tag_on_enter(&catalog, &query()).cloned();
    let target_slug = target.as_ref().map(|t| t.slug.clone());
    let picked = selected.clone();
    // Enter adds the top match and keeps the picker open for the next.
    let add_target = move |typed: String| {
        let Some(tag) = pickers::deck_tag_on_enter(&catalog, &typed).cloned() else {
            return;
        };
        if pickers::enter_adds_tag(&picked, &tag.slug) {
            on_toggle.call(tag.slug.clone());
        }
        focused.set(Some(tag));
        query.set(String::new());
    };

    rsx! {
        div { class: "{screen_class}", style: layer().map(|z| format!("--overlay-z: {z};")),
            // A screen over another paints its own backdrop, since .screen is
            // clear and the one beneath would show through.
            if backdrop {
                ::components::GridCells { still: true }
            }
            if open() {
                ScreenHeader { back: move |()| back.call(()), search: false }

                div { class: "screen-content content-enter tag-screen",
                    ScreenTitle { title: Picker::DeckTags.title(), on_hint: move |()| hint_open.set(true) }
                    div { class: "tag-controls",
                        div { class: "tag-controls-head",
                            span { class: "stat-chip stat-chip-p5 tag-count", "{selected.len()}/{MAX_DECK_TAGS}" }
                            if !selected.is_empty() {
                                button {
                                    class: "clear-btn",
                                    onclick: move |_| {
                                        on_clear.call(());
                                        focused.set(None);
                                    },
                                    "\u{00d7}"
                                }
                            }
                        }

                        PickerSearch {
                            id: "tag-search",
                            placeholder: "Search tags",
                            query,
                            on_enter: add_target,
                        }

                        div { class: "tag-def-bar",
                            if let Some(tag) = focused() {
                                div { class: "tag-def-name", "{tag.display_name}" }
                                div { class: "tag-def-text", "{tag.description}" }
                            } else {
                                div { class: "tag-def-name", "{pickers::PICKER_BAR_HINT}" }
                                div { class: "tag-def-text", "{Picker::DeckTags.bar_empty()}" }
                            }
                        }
                    }

                    div { class: "tag-grid",
                        if results.is_empty() {
                            div { class: "chip-unselected", "No results" }
                        } else {
                            for tag in results {
                                {
                                    let slug = tag.slug.clone();
                                    let label = tag.display_name.clone();
                                    let view = tag;
                                    let is_selected = selected.contains(&slug);
                                    rsx! {
                                        PickerChoice { key: "{slug}", target: target_slug.as_deref() == Some(slug.as_str()),
                                            Chip {
                                                selected: is_selected,
                                                onclick: move |_| {
                                                    focused.set(Some(view.clone()));
                                                    // Clear the search so the full grid returns after picking.
                                                    query.set(String::new());
                                                    on_toggle.call(slug.clone());
                                                },
                                                "{label}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Save as the action dock's checkmark, pinned bottom right.
                div { class: "action-dock action-dock-right",
                    DockAction {
                        label: "Save",
                        icon: icons::CHECK,
                        disabled: unchanged,
                        onclick: move |()| on_save.call(()),
                    }
                }

                ContentHintDialog {
                    open: hint_open,
                    content: Picker::DeckTags.hint(),
                    actions: components::hint::guide_for_screen(zwipe_ui::hint::HintTopic::DeckTags),
                }
            }
        }
    }
}
