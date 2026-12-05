//! The oracle tag dictionary: every oracle tag and its description, browsed
//! by letter or searched, with `Examples` and `Use` on each row. Not a
//! route; it opens over the picker or filter that asked.
//!
//! A host mounts it while open and adopts the tag `Use` hands back:
//!
//! ```ignore
//! if dictionary_open() {
//!     OracleTagDictionary { open: dictionary_open, on_use: move |slug: String| adopt(slug) }
//! }
//! ```
//!
//! Where the kit draws a sheet form as a modal it is the kit's modal, wide
//! enough to read in, with the title bar's × and the Search label and box,
//! the letters and the list inside; below that it is the app's full-screen
//! overlay. While it is the topmost modal, over the sheet that opened it,
//! `/` focuses the search, a letter key jumps to that letter while the search
//! is empty and unfocused, and Esc closes it, as the × or the header's back
//! arrow do. The page's own keys stand down while it is open.

use components::keys::{DICTIONARY, focus_by_id, use_modal_keys};
use components::{
    BackArrow, Button, ButtonVariant, ClearWrap, PageHeader, SheetFrame, SheetWide,
    use_overlay_back,
};
use dioxus::prelude::*;
use dioxus_primitives::toast::use_toast;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::card::oracle_tag::OracleTag;
use zwipe_ui::dictionary;
use zwipe_ui::telemetry::vocabulary::{OracleTagScreen, Screen};

use crate::inbound::catalog::CatalogCache;
use crate::inbound::chrome::ghost::{GhostChip, GhostText, GhostWords};
use crate::inbound::chrome::media::{KIT_MODAL_PX, use_min_width};
use crate::inbound::chrome::one_time_hint::{OneTimeHint, OneTimeHintDialog, use_one_time_hint};
use crate::inbound::screens::oracle_tag_examples::OracleTagExamples;
use crate::inbound::telemetry;

/// The search input's id, for `/`.
const SEARCH_ID: &str = "oracle-tag-dictionary-search";

/// The dictionary over its host while `open`. `on_use` takes the slug of
/// the row whose `Use` was pressed.
#[component]
pub fn OracleTagDictionary(mut open: Signal<bool>, on_use: EventHandler<String>) -> Element {
    telemetry::use_telemetry_screen(Screen::OracleTag(OracleTagScreen::Dictionary));
    let layer = use_overlay_back(open);
    let client: Signal<ZwipeClient> = use_context();
    let cache: CatalogCache = use_context();
    let toast = use_toast();
    let hint_open = use_one_time_hint(OneTimeHint::OracleTagDictionary);
    let mut selected_letter = use_signal(|| 'a');
    let mut query = use_signal(String::new);
    let mut examples_open = components::use_kept("otag-examples open", || false);
    let mut examples_slug = components::use_kept("otag-examples slug", String::new);
    let modal = use_min_width(KIT_MODAL_PX);
    // The modal mounts shut and opens a frame later, so it settles in.
    let mut shown = use_signal(|| false);
    use_effect(move || shown.set(true));

    use_hook(move || cache.ensure_oracle_tags(client));
    let mut warned = use_signal(|| false);
    use_effect(move || {
        if cache.0.read().oracle_tags.is_failed() && !*warned.peek() {
            warned.set(true);
            crate::inbound::chrome::toast::raise(
                toast,
                &zwipe_ui::screens::oracle_tag_dictionary::load_failed_toast(),
            );
        }
    });

    use_modal_keys(
        DICTIONARY,
        Callback::new(move |key: String| {
            if key == "/" {
                focus_by_id(SEARCH_ID);
                return;
            }
            let mut chars = key.chars();
            if let (Some(c), None) = (chars.next(), chars.next())
                && c.is_ascii_alphabetic()
                && query.peek().trim().is_empty()
                && !*examples_open.peek()
            {
                selected_letter.set(c.to_ascii_lowercase());
            }
        }),
    );

    let catalog = cache.0.read();
    let slot = &catalog.oracle_tags;
    let body = if let Some(tags) = slot.ready() {
        let q = query().trim().to_lowercase();
        let searching = !q.is_empty();
        let rail = dictionary::letters(tags);
        let letter = selected_letter();
        let rows = dictionary::rows_for(tags, &q, letter);
        rsx! {
            div { class: "web-dict-browse",
                div { class: "dict-controls",
                    div { class: "chip-row",
                        label { class: "stat-chip stat-chip-p1 chip-row-label", r#for: SEARCH_ID, "Search" }
                        ClearWrap {
                            filled: !query().is_empty(),
                            on_clear: move |()| query.set(String::new()),
                            input {
                                class: "input input-compact",
                                id: SEARCH_ID,
                                r#type: "text",
                                placeholder: "Search tags or descriptions",
                                value: "{query()}",
                                autocapitalize: "none",
                                autocorrect: "off",
                                spellcheck: "false",
                                oninput: move |event| query.set(event.value()),
                            }
                        }
                    }
                    div { class: "dict-letter-rail scroll-fade-x",
                        for c in rail {
                            button {
                                key: "{c}",
                                class: if !searching && c == letter { "chip selected" } else { "chip" },
                                onclick: move |_| {
                                    query.set(String::new());
                                    selected_letter.set(c);
                                },
                                "{c.to_ascii_uppercase()}"
                            }
                        }
                    }
                }
                div { class: "dict-list",
                    if rows.is_empty() {
                        if searching {
                            div { class: "dict-empty",
                                span { class: "chip-note", "No tags match \u{201c}{q}\u{201d}." }
                            }
                        } else {
                            div { class: "dict-empty",
                                span { class: "chip-note", "No tags start with {letter.to_ascii_uppercase()}." }
                            }
                        }
                    } else {
                        for t in rows {
                            DictionaryRow {
                                key: "{t.slug}",
                                tag: t,
                                on_examples: move |slug: String| {
                                    examples_slug.set(slug);
                                    examples_open.set(true);
                                },
                                on_use,
                            }
                        }
                    }
                }
            }
        }
    } else if slot.is_failed() {
        rsx! {
            div { class: "dict-empty",
                span { class: "chip-note", "Couldn't load the dictionary. Close it and try again." }
            }
        }
    } else {
        rsx! { DictionarySkeleton {} }
    };
    drop(catalog);

    let examples = rsx! {
        if examples_open() {
            for slug in [examples_slug()] {
                OracleTagExamples { key: "{slug}", open: examples_open, slug }
            }
        }
    };
    if modal() {
        return rsx! {
            DictionaryModal { open, layer: layer(), shown: shown(), hint_open, body }
            OneTimeHintDialog { hint: OneTimeHint::OracleTagDictionary, open: hint_open }
            {examples}
        };
    }

    rsx! {
        div {
            class: "screen dict-overlay web-large-modal web-dictionary",
            style: layer().map(|z| format!("--overlay-z: {z};")),
            components::GridCells { still: true }
            PageHeader {
                title: "Oracle tags",
                leading: rsx! {
                    BackArrow { class: "page-header-support", onclick: move |()| open.set(false) }
                },
                on_hint: move |()| {
                    let mut hint_open = hint_open;
                    hint_open.set(true);
                },
            }
            div { class: "screen-content content-enter", {body} }
            OneTimeHintDialog { hint: OneTimeHint::OracleTagDictionary, open: hint_open }
            {examples}
        }
    }
}

/// One tag: its slug, description (or `No description yet`), parent tags,
/// then `Examples` and `Use`.
#[component]
fn DictionaryRow(
    tag: OracleTag,
    on_examples: EventHandler<String>,
    on_use: EventHandler<String>,
) -> Element {
    let slug_examples = tag.slug.clone();
    let slug_use = tag.slug.clone();
    rsx! {
        div { class: "dict-row",
            div { class: "dict-slug", "{tag.slug}" }
            div { class: "dict-desc",
                if let Some(desc) = tag.description.clone() {
                    "{desc}"
                } else {
                    span { class: "dict-desc-missing", "No description yet" }
                }
            }
            if !tag.parent_slugs.is_empty() {
                div { class: "dict-parents",
                    for parent in tag.parent_slugs.iter() {
                        span { key: "{parent}", class: "dict-parent", "{parent}" }
                    }
                }
            }
            hr { class: "dict-row-divider" }
            div { class: "dict-row-actions",
                button {
                    class: "chip",
                    onclick: move |_| on_examples.call(slug_examples.clone()),
                    "Examples"
                }
                button { class: "chip", onclick: move |_| on_use.call(slug_use.clone()), "Use" }
            }
        }
    }
}

/// The dictionary while the catalog loads: the search box, a rail of empty
/// letter chips and seven rows, each a slug and its description in the
/// loaded row's own elements.
#[component]
fn DictionarySkeleton() -> Element {
    rsx! {
        div { class: "web-dict-browse",
            div { class: "dict-controls",
                div { class: "chip-row",
                    span { class: "stat-chip stat-chip-p1 chip-row-label", "Search" }
                    div { class: "skeleton-bar dict-skeleton-search" }
                }
                div { class: "dict-letter-rail scroll-fade-x",
                    for i in 0..12 {
                        GhostChip { key: "{i}", chars: 1, button: true }
                    }
                }
            }
            div { class: "dict-list",
                for (i, (slug, desc)) in [(14, 70), (9, 52), (18, 88), (11, 61), (16, 47), (8, 79), (13, 58)].into_iter().enumerate() {
                    div { key: "{i}", class: "dict-row",
                        div { class: "dict-slug", GhostText { chars: slug } }
                        div { class: "dict-desc", GhostWords { chars: desc } }
                    }
                }
            }
        }
    }
}

/// The dictionary as the kit's modal, from the kit's modal width on: a dimmed backdrop that closes
/// it, then the sheet titled Oracle tags with its × and `?` (`hint_open`) over `body`. It draws at
/// its own `layer`, its place among the open overlays, so it sits over a filter drawer opened
/// before it even inside a host with a layer of its own (the commander swipe screen); without
/// one it falls back to the stylesheet's.
#[component]
fn DictionaryModal(
    mut open: Signal<bool>,
    layer: Option<u32>,
    shown: bool,
    hint_open: Signal<bool>,
    body: Element,
) -> Element {
    let class = if shown {
        "bottom-sheet show"
    } else {
        "bottom-sheet"
    };
    rsx! {
        div {
            class: "web-dict-sheet",
            style: layer.map(|z| format!("--overlay-z: {z};")),
            SheetFrame { wide: SheetWide::Modal,
                div {
                    class: if shown { "sheet-backdrop show" } else { "sheet-backdrop" },
                    onclick: move |_| open.set(false),
                }
                div {
                    class,
                    role: "dialog",
                    "aria-label": "Oracle tags",
                    "aria-modal": "true",
                    div { class: "sheet-header", style: "position: relative;",
                        button {
                            class: "sheet-close",
                            "aria-label": "Close",
                            onclick: move |_| open.set(false),
                            "\u{00d7}"
                        }
                        span { class: "sheet-title", "Oracle tags" }
                        Button {
                            variant: ButtonVariant::Action,
                            class: "drawer-sheet-hint",
                            onclick: move |_| {
                                let mut hint_open = hint_open;
                                hint_open.set(true);
                            },
                            "?"
                        }
                    }
                    div { class: "sheet-content", {body} }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use dioxus::dioxus_core::NoOpMutations;

    use super::*;

    #[test]
    fn the_wide_dictionary_draws_at_its_own_place_over_what_opened_before_it() {
        fn app() -> Element {
            let open = use_signal(|| true);
            let hint_open = use_signal(|| false);
            rsx! {
                // A host with a layer of its own, as the commander swipe screen is at 200, whose
                // filter drawer sits at 202: the dictionary opened over it is at 204.
                div { style: "--overlay-z: 200;",
                    DictionaryModal {
                        open,
                        layer: Some(204),
                        shown: true,
                        hint_open,
                        body: rsx! { p { "list" } },
                    }
                }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dom.render_immediate(&mut NoOpMutations);
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains(r#"<div class="web-dict-sheet" style="--overlay-z: 204;">"#),
            "its own layer, not the host's 200: {html}"
        );
        assert!(html.contains(r#"aria-modal="true""#), "{html}");
    }
}
