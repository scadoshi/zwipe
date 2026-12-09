//! Full-screen oracle-tag picker for a deck's declared strategy tags.
//!
//! Mirrors the [`TagSelect`](super::tag_select::TagSelect) overlay, but for the
//! granular oracle tags: it fetches the ~4,600-tag catalog, shows a curated
//! default grid up front (only entries the backend still serves), exposes the
//! rest through search, and writes selected slugs into the deck. Tapping a tag
//! reveals its definition in the pinned bar. Picking a Deck Tag pre-seeds some of
//! these (handled by the host screen); here the user tunes the set.

use components::hint::ContentHintDialog;
use components::{
    Button, ButtonVariant, Chip, DialogAction, DockAction, PickerChoice, PickerSearch, ScreenTitle,
    icons, use_overlay_back_action, use_picker_search,
};
use dioxus::prelude::*;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::card::oracle_tag::OracleTag;
use zwipe_core::domain::deck::MAX_DECK_ORACLE_TAGS;
use zwipe_ui::deck::pickers::{self, Picker};

use crate::inbound::components::catalog_cache::CatalogCache;
use crate::inbound::components::held_open;
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::screens::oracle_tag_dictionary::OracleTagDictionary;

/// In-place oracle-tag picker, up while `open`. `selected` holds the deck's oracle tag slugs; a chip tap goes to `on_toggle`, the × to `on_clear` and the dictionary's Use to `on_adopt`. The dock's checkmark (`on_save`) stays off while `unchanged`; the header's back arrow and the OS back gesture go to `on_back`: the form puts back the tags it opened on, asking first (`asking`) when that throws a pick away.
#[component]
pub(crate) fn OracleTagSelect(
    open: ReadSignal<bool>,
    /// Whether the form is asking before this picker's Back throws its picks away.
    asking: ReadSignal<bool>,
    selected: Vec<String>,
    unchanged: bool,
    on_toggle: EventHandler<String>,
    on_clear: EventHandler<()>,
    on_adopt: EventHandler<String>,
    on_save: EventHandler<()>,
    on_back: EventHandler<()>,
) -> Element {
    let client: Signal<ZwipeClient> = use_context();
    let cache: CatalogCache = use_context();
    let mut query = use_picker_search(open);
    let mut focused = use_signal(|| Option::<OracleTag>::None);
    // Each opening starts the bar on its hint, not the last chip tapped.
    use_effect(move || {
        if open() {
            focused.set(None);
        }
    });
    let mut hint_open = use_signal(|| false);
    // Dictionary overlay, stacked above this picker; its Use button adopts a tag
    // and stays in place, toasting the outcome.
    let mut dict_open = use_signal(|| false);
    let open_dictionary = use_callback(move |()| dict_open.set(true));

    // Back, and the OS back gesture, revert to the tags it opened on.
    let back = use_callback(move |(): ()| on_back.call(()));
    // Off the stack while the form asks about discarding, so Keep puts it back on top.
    let listening = use_memo(move || open() && !asking());
    let layer = use_overlay_back_action(listening.into(), back);

    // Read the shared app-wide oracle-tag catalog (prefetched at startup), warming
    // / revalidating it on open. One copy is shared with the dictionary + filter.
    use_effect(move || {
        cache.ensure_oracle_tags(client);
    });

    let backdrop = held_open::use_held_open(open);
    let screen_class = if open() {
        "screen swipe-select-screen show"
    } else {
        "screen swipe-select-screen"
    };

    let catalog = cache.0.read();
    let tags: &[OracleTag] = catalog.oracle_tags.ready().map_or(&[], Vec::as_slice);
    let sel = selected;

    // Empty search shows the server-marked curated grid plus any selected
    // slug, alphabetical; a search shows the best ranked matches.
    let q = query();
    let results: Vec<OracleTag> = if !open() || tags.is_empty() {
        Vec::new()
    } else {
        pickers::oracle_tag_results(tags, &sel, &q)
    };
    let target = if results.is_empty() {
        None
    } else {
        pickers::oracle_tag_on_enter(tags, &sel, &q)
    };
    let target_slug = target.as_ref().map(|t| t.slug.clone());
    let picked = sel.clone();
    // Enter adds the top match and keeps the picker open for the next.
    let add_target = move |typed: String| {
        let tag = {
            let read = cache.0.read();
            let all: &[OracleTag] = read.oracle_tags.ready().map_or(&[], Vec::as_slice);
            pickers::oracle_tag_on_enter(all, &picked, &typed)
        };
        let Some(tag) = tag else {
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
                    ScreenTitle { title: Picker::OracleTags.title(), on_hint: move |()| hint_open.set(true) }
                    div { class: "tag-controls",
                        div { class: "tag-controls-head",
                            Button {
                                variant: ButtonVariant::Small,
                                class: "dict-btn-fill",
                                onclick: move |_| dict_open.set(true),
                                "Dictionary"
                            }
                            span { class: "stat-chip stat-chip-p5 tag-count", "{sel.len()}/{MAX_DECK_ORACLE_TAGS}" }
                            if !sel.is_empty() {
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
                            id: "oracle-tag-search",
                            placeholder: "Search all Oracle tags",
                            query,
                            on_enter: add_target,
                        }

                        div { class: "tag-def-bar",
                            if let Some(t) = focused() {
                                div { class: "tag-def-name", "{t.slug}" }
                                div { class: "tag-def-text",
                                    { t.description.unwrap_or_else(|| pickers::ORACLE_TAG_NO_DESCRIPTION.to_string()) }
                                }
                            } else {
                                div { class: "tag-def-name", "{pickers::PICKER_BAR_HINT}" }
                                div { class: "tag-def-text", "{Picker::OracleTags.bar_empty()}" }
                            }
                        }
                    }

                    div { class: "tag-grid",
                        if tags.is_empty() {
                            // Bare chips of mixed widths, like a page of tags.
                            for (i , size) in ["lg", "md", "xl", "sm", "md", "lg", "md", "sm", "xl", "md", "lg", "sm"].iter().enumerate() {
                                div { key: "{i}", class: "skeleton-bar skeleton-chip skeleton-chip-{size}" }
                            }
                        } else if results.is_empty() {
                            div { class: "chip-unselected", "No results" }
                        } else {
                            for t in results {
                                {
                                    let slug = t.slug.clone();
                                    let is_sel = sel.contains(&slug);
                                    let tag_for_focus = t.clone();
                                    rsx! {
                                        PickerChoice { key: "{slug}", target: target_slug.as_deref() == Some(slug.as_str()),
                                            Chip {
                                                selected: is_sel,
                                                onclick: move |_| {
                                                    focused.set(Some(tag_for_focus.clone()));
                                                    // Clear the search so the curated grid returns after picking.
                                                    query.set(String::new());
                                                    on_toggle.call(slug.clone());
                                                },
                                                "{t.slug}"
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
                    content: Picker::OracleTags.hint(),
                    actions: [DialogAction::Confirm {
                        label: "Dictionary".into(),
                        danger: false,
                        on_confirm: open_dictionary,
                    }]
                    .into_iter()
                    .chain(components::hint::guide_for_screen(zwipe_ui::hint::HintTopic::OracleTags))
                    .collect(),
                }

                if dict_open() {
                    OracleTagDictionary { open: dict_open, on_use: move |slug: String| on_adopt.call(slug) }
                }
            }
        }
    }
}
