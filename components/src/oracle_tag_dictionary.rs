//! The oracle tag dictionary: every oracle tag and its description, browsed by letter or
//! searched, with `Examples` and `Use` on each row, in the shared side drawer at every width on
//! the web and in the app. Not a route; it opens over the picker or filter that asked.
//!
//! The host mounts it for good and opens it with `open`, so it slides in and out as every drawer
//! does. It reads the host's catalog and hands back what only the host can do: fetching the
//! catalog, the one-time hint, the examples for a tag and the tag `Use` adopts.
//!
//! While it is the topmost modal, over the sheet that opened it, `/` focuses the search, a letter
//! key jumps to that letter while the search is empty and unfocused, and Esc closes it, as the ×
//! does. The page's own keys stand down while it is open.
//!
//! What the dictionary knows and does is `zwipe_ui::screens::oracle_tag_dictionary`; this draws
//! its state and hands its effects to the host.

use dioxus::prelude::*;
use zwipe_core::domain::card::oracle_tag::{self, OracleTag};
use zwipe_ui::screens::oracle_tag_dictionary::{
    self as model, Action, Body, Catalog as Tags, Destination, Effect, List, State,
};
use zwipe_ui::stores::catalog::Catalog;
use zwipe_ui::toast::Toast;

use crate::keys::{DICTIONARY, focus_by_id, use_modal_keys};
use crate::{
    ChipGhost, CompactField, DrawerSheet, GhostText, GhostWords, use_content_held, use_overlay_back,
};

/// The search input's id, for `/`.
const SEARCH_ID: &str = "oracle-tag-dictionary-search";

/// The drawer's class, which [`DICTIONARY`] names for its keys.
const DICTIONARY_CLASS: &str = "dict-drawer";

/// The dictionary's drawer, open while `open`, over the host's `catalog`. Each open is a fresh
/// visit: browsing `a`, nothing searched. As it opens it calls `on_open`, where the host offers
/// its one-time hint and fetches the oracle tags unless they are fresh. The title bar's `?` calls `on_hint`, a row's `Examples` `on_examples` with
/// its slug and its `Use` `on_use`. A failed catalog raises its toast through `on_toast`.
#[component]
pub fn OracleTagDictionary(
    open: Signal<bool>,
    catalog: ReadSignal<Catalog>,
    on_use: EventHandler<String>,
    on_examples: EventHandler<String>,
    on_open: EventHandler<()>,
    on_hint: EventHandler<()>,
    on_toast: EventHandler<Toast>,
) -> Element {
    let layer = use_overlay_back(open);
    let held = use_content_held(open.into());
    let mut model = use_signal(State::new);
    let mut dispatch = move |action: Action| {
        let effects = model.write().update(action);
        for effect in effects {
            match effect {
                Effect::OfferHint(_) => on_open.call(()),
                Effect::EnsureCatalog => {}
                Effect::AdoptTag(slug) => on_use.call(slug),
                Effect::Navigate(Destination::Previous) => {
                    let mut open = open;
                    open.set(false);
                }
                Effect::Navigate(Destination::Examples(slug)) => on_examples.call(slug),
                Effect::Toast(toast) => on_toast.call(toast),
            }
        }
    };

    // Each open starts a fresh visit.
    use_effect(move || {
        if open() {
            model.set(State::new());
            dispatch(Action::Load);
        }
    });
    let failed = use_memo(move || catalog.read().oracle_tags.is_failed());
    use_effect(move || {
        if failed() && *open.peek() {
            dispatch(Action::CatalogFailed);
        }
    });

    let on_key = use_callback(move |key: String| {
        if key == "/" {
            focus_by_id(SEARCH_ID);
            return;
        }
        // A lowercase letter jumps the list; Shift with a letter stays free for the page's own
        // shortcuts, such as Shift+H.
        let mut chars = key.chars();
        if let (Some(c), None) = (chars.next(), chars.next())
            && c.is_ascii_lowercase()
            && model.peek().query().trim().is_empty()
        {
            dispatch(Action::PickLetter(c));
            document::eval(&format!(
                "document.querySelector('.dict-letter-rail [data-letter=\"{c}\"]')?.scrollIntoView({{ inline: 'nearest', block: 'nearest' }});"
            ));
        }
    });

    // The rows are worked out only while the drawer shows them.
    let body = held().then(|| {
        let cache = catalog.read();
        let slot = &cache.oracle_tags;
        let tags = match slot.ready() {
            Some(data) => Tags::Loaded(data),
            None if slot.is_failed() => Tags::Failed,
            None => Tags::Loading,
        };
        model.read().body(tags)
    });
    let query = model.read().query().to_owned();
    let list_key = format!("{}:{query}", model.read().letter());

    rsx! {
        // The newest key listener takes the page's keys, so the dictionary's is there only
        // while it is open: the page under a shut dictionary keeps its own.
        if open() {
            DictionaryKeys { on_key }
        }
        DrawerSheet {
            layer: layer(),
            open,
            title: model::TITLE,
            on_close: move |()| dispatch(Action::Back),
            on_hint: move |()| on_hint.call(()),
            class: DICTIONARY_CLASS,
            div { class: "dict-browse",
                match body {
                    None | Some(Body::Loading) => rsx! { DictionarySkeleton {} },
                    Some(Body::Failed(line)) => rsx! {
                        div { class: "dict-empty",
                            span { class: "chip-note", "{line}" }
                        }
                    },
                    Some(Body::Browse { rail, list }) => rsx! {
                        div { class: "dict-controls",
                            div { class: "chip-row",
                                CompactField {
                                    id: SEARCH_ID,
                                    label: "Search",
                                    aria_label: model::SEARCH_PLACEHOLDER,
                                    value: query,
                                    on_input: move |typed| dispatch(Action::Search(typed)),
                                    on_clear: move |()| dispatch(Action::Search(String::new())),
                                }
                            }
                            LetterRail {
                                for chip in rail {
                                    button {
                                        key: "{chip.letter}",
                                        "data-letter": "{chip.letter}",
                                        class: if chip.picked { "chip selected" } else { "chip" },
                                        onclick: move |_| dispatch(Action::PickLetter(chip.letter)),
                                        "{chip.label}"
                                    }
                                }
                            }
                        }
                        // A fresh scroll box starts at the first result. Chromium can keep the
                        // last fade when a shorter list stops scrolling in the same box.
                        for list in [list] {
                            TagList { key: "{list_key}",
                                match list {
                                    List::Empty(line) => rsx! {
                                        div { class: "dict-empty",
                                            span { class: "chip-note", "{line}" }
                                        }
                                    },
                                    // A letter switch or a search changes every row's key, so the
                                    // rows mount again and their entrance plays.
                                    List::Rows(rows) => rsx! {
                                        for tag in rows {
                                            DictionaryRow {
                                                key: "{tag.slug}",
                                                tag,
                                                on_examples: move |slug| dispatch(Action::OpenExamples(slug)),
                                                on_use: move |slug| dispatch(Action::Use(slug)),
                                            }
                                        }
                                    },
                                }
                            }
                        }
                    },
                }
            }
        }
    }
}

/// The open dictionary's key listener, which hands each key to `on_key` while the dictionary is
/// the topmost modal. It draws nothing.
#[component]
fn DictionaryKeys(on_key: Callback<String>) -> Element {
    use_modal_keys(DICTIONARY, on_key);
    rsx! {}
}

/// One tag: its display name, description (or `No description yet`), parent tags by display
/// name, then `Examples` and `Use`.
#[component]
fn DictionaryRow(
    tag: OracleTag,
    on_examples: EventHandler<String>,
    on_use: EventHandler<String>,
) -> Element {
    let slug_examples = tag.slug.clone();
    let slug_use = tag.slug.clone();
    let name = oracle_tag::display_name(&tag.slug);
    rsx! {
        div { class: "dict-row",
            div { class: "dict-name", "{name}" }
            div { class: "dict-desc",
                if let Some(desc) = tag.description.clone() {
                    "{desc}"
                } else {
                    span { class: "dict-desc-missing", {model::NO_DESCRIPTION} }
                }
            }
            if !tag.parent_slugs.is_empty() {
                div { class: "dict-parents",
                    for parent in tag.parent_slugs.iter() {
                        span { key: "{parent}", class: "dict-parent", {oracle_tag::display_name(parent)} }
                    }
                }
            }
            div { class: "dict-row-actions",
                button {
                    class: "chip",
                    onclick: move |_| on_examples.call(slug_examples.clone()),
                    {model::EXAMPLES}
                }
                button {
                    class: "chip",
                    onclick: move |_| on_use.call(slug_use.clone()),
                    {model::USE}
                }
            }
        }
    }
}

/// A sideways swipe scrolls the letters without starting a drawer pull.
#[component]
fn LetterRail(children: Element) -> Element {
    rsx! {
        div {
            class: "dict-letter-rail chip-scroller scroll-fade-x",
            onpointerdown: move |event| event.stop_propagation(),
            {children}
        }
    }
}

/// The fade fallback watches the first child for size changes as search results change.
#[component]
fn TagList(children: Element) -> Element {
    rsx! {
        div { class: "dict-list scroll-fade-y",
            div { class: "dict-rows", {children} }
        }
    }
}

/// The dictionary while the catalog loads: the search box, a rail of empty letter chips and
/// seven rows, each a name and its description in the loaded row's own elements.
#[component]
fn DictionarySkeleton() -> Element {
    rsx! {
        div { class: "dict-controls",
            div { class: "chip-row",
                span { class: "chip-row-label", "Search" }
                div { class: "skeleton-bar dict-skeleton-search" }
            }
            LetterRail {
                for i in 0..12 {
                    ChipGhost { key: "{i}", label: "M" }
                }
            }
        }
        TagList {
            for (i, (name, desc)) in [(14, 70), (9, 52), (18, 88), (11, 61), (16, 47), (8, 79), (13, 58)].into_iter().enumerate() {
                div { key: "{i}", class: "dict-row",
                    div { class: "dict-name", GhostText { chars: name } }
                    div { class: "dict-desc", GhostWords { chars: desc } }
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
    fn the_dictionary_fades_the_letters_and_tags_on_their_own_axes() {
        let html = dioxus_ssr::render_element(rsx! { DictionarySkeleton {} });
        assert!(
            html.contains("dict-letter-rail chip-scroller scroll-fade-x"),
            "{html}"
        );
        assert!(html.contains("dict-list scroll-fade-y"), "{html}");
    }

    /// The `--overlay-z` on the first element whose class starts with `class`.
    fn layer_of(html: &str, class: &str) -> Option<u32> {
        let at = html.find(&format!("class=\"{class}"))?;
        let tag = html.get(at..)?.split('>').next()?;
        let z = tag.split("--overlay-z: ").nth(1)?;
        z.split(';').next()?.trim().parse().ok()
    }

    #[test]
    fn the_dictionary_opens_as_a_drawer_over_the_overlay_that_opened_it() {
        fn app() -> Element {
            let stack = crate::use_overlay_back_stack();
            use_context_provider(|| stack);
            // The filter drawer the dictionary opens from, open first.
            let filter = use_signal(|| true);
            let filter_layer = use_overlay_back(filter);
            let open = use_signal(|| true);
            let catalog = use_signal(Catalog::default);
            rsx! {
                div { class: "filter-stand-in", style: filter_layer().map(|z| format!("--overlay-z: {z};")) }
                OracleTagDictionary {
                    open,
                    catalog,
                    on_use: |_| {},
                    on_examples: |_| {},
                    on_open: |()| {},
                    on_hint: |()| {},
                    on_toast: |_| {},
                }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        for _ in 0..4 {
            dom.process_events();
            dom.render_immediate(&mut NoOpMutations);
        }
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains("bottom-sheet show sheet-pulls drawer-every-width dict-drawer"),
            "the shared drawer, shown: {html}"
        );
        assert!(html.contains(r#"aria-modal="true""#), "{html}");
        let filter = layer_of(&html, "filter-stand-in").expect("the filter's layer");
        let dictionary = layer_of(&html, "bottom-sheet show").expect("the dictionary's layer");
        assert!(
            dictionary > filter,
            "opened after the filter, it draws over it: {dictionary} over {filter}"
        );
    }
}
