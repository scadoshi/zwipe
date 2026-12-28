//! The guide pages zwipe.net and the web app both draw: [`GuideIndex`] (the
//! search, the tag chips and a row per guide) and [`GuideArticle`] (the
//! article, its "In the app" gallery and its related guides). The guides
//! are [`zwipe_core::content::guides`] and what they show is
//! [`zwipe_ui::guides`]. Each host passes `href`, a guide's
//! path on its own site, so a guide link stays on the site it was clicked
//! on; each site serves the screenshots itself. The pages are flat, on the page color: no
//! panels, and a list's rows set off by rules.

use std::cell::Cell;
use std::rc::Rc;

use dioxus::prelude::*;
use orangui::{GalleryFooter, GalleryFrame, HintKey};
use zwipe_core::content::Surface;
use zwipe_core::content::guides::{self as guide_content, Block, Guide, image_path, image_size};
use zwipe_ui::guides::{self, GALLERY_KEYS, IndexFilter, Inline, Shot};
use zwipe_ui::hint::KeyIcon;

use crate::hint::KeyGlyph;
use crate::keys::use_scoped_keys;
use crate::media_frame::MediaFrame;
use crate::{CompactField, ScreenHintButton, use_title_in_header};

/// The rows' deal-in stagger per row, in milliseconds.
const DEAL_STAGGER_MS: usize = 35;

/// The last row whose deal-in waits longer than the one before it, so a
/// long list doesn't trail on for a second.
const DEAL_STAGGER_CAP: usize = 8;

/// A guide line: `backtick` keywords as highlighted spans, `[[icon]]`
/// tokens as the icon button's own icon in a hint key, so a guide never
/// describes an icon in words, and `[[guide:slug]]` tokens as an inline link
/// to that guide, at `href` of its slug, under its title. An unknown icon or
/// guide shows its token.
fn inline(text: &str, href: Callback<&'static str, String>) -> Element {
    let runs = guides::tokens(text);
    rsx! {
        for run in runs {
            match run {
                Inline::Keyword(s) => rsx! { span { class: "guide-kw", "{s}" } },
                Inline::Text(s) => rsx! { "{s}" },
                Inline::Icon(name) => match KeyIcon::from_name(name) {
                    Some(icon) => rsx! { HintKey { KeyGlyph { icon } } },
                    None => rsx! { "[[{name}]]" },
                },
                Inline::Guide(slug) => match guide_content::find(slug) {
                    Some(g) => rsx! { Link { to: href(g.slug), "{g.title}" } },
                    None => rsx! { "[[guide:{slug}]]" },
                },
            }
        }
    }
}

/// One block of an article's text, its guide links at `href` of their slugs.
fn text_block(block: &'static Block, href: Callback<&'static str, String>) -> Element {
    match block {
        Block::Lead(t) => rsx! { p { class: "guide-lead", {inline(t, href)} } },
        Block::H2(t) => rsx! { h2 { class: "guide-h2", id: guides::heading_anchor(t), "{t}" } },
        Block::P(t) => rsx! { p { class: "guide-p", {inline(t, href)} } },
        Block::Steps(items) => rsx! {
            ol { class: "guide-steps",
                for it in items.iter() {
                    li { {inline(it, href)} }
                }
            }
        },
        Block::Bullets(items) => rsx! {
            ul { class: "guide-bullets",
                for it in items.iter() {
                    li { {inline(it, href)} }
                }
            }
        },
        Block::Swipe(rows) => rsx! {
            ul { class: "guide-swipe",
                for (dir , meaning) in rows.iter() {
                    li {
                        "Swipe "
                        span { class: "{guides::swipe_class(dir)}", "{dir}" }
                        " to {meaning}."
                    }
                }
            }
        },
        Block::Note(t) => rsx! { aside { class: "guide-note", {inline(t, href)} } },
        Block::Diagram(t) => rsx! {
            div { class: "guide-diagram",
                pre { class: "scroll-fade-x", "{t}" }
            }
        },
        // The screenshots show in the gallery, and the article reads its
        // blocks through `blocks_on`, which opens every `Only` first.
        Block::Image { .. } | Block::Only(..) => rsx! {},
    }
}

/// The guide's screenshots, one at a time with the gallery's previous and
/// next chrome and the shot's caption under it. The arrow keys, and `h` and
/// `l`, step it while focus is in the gallery or on nothing.
#[component]
fn GuideGallery(shots: Vec<Shot>) -> Element {
    let mut index = use_signal(|| 0usize);
    let total = shots.len();
    use_scoped_keys(
        ".guide-gallery-col",
        &GALLERY_KEYS,
        Callback::new(move |key: String| {
            if let Some(step) = guides::gallery_step(&key) {
                let at = index();
                index.set(guides::stepped(at, total, step));
            }
        }),
    );
    let i = index().min(total.saturating_sub(1));
    // The shot shown before this one, kept under it while it fades in: (shown, before it).
    let trail = use_hook(|| Rc::new(Cell::new((i, None::<usize>))));
    let (was, _) = trail.get();
    if was != i {
        trail.set((i, Some(was)));
    }
    let before = trail
        .get()
        .1
        .and_then(|b| shots.get(b).map(|shot| (b, *shot)));
    let Some(&Shot { file, alt, caption }) = shots.get(i) else {
        return rsx! {};
    };
    let src = image_path(file);
    rsx! {
        GalleryFrame { index, total, noun: "screenshot", class: "guide-gallery-body",
            div { class: "media-stack",
                if let Some((b, Shot { file: b_file, alt: b_alt, .. })) = before {
                    MediaFrame { key: "{b}", size: image_size(b_file).into(), class: "media-leaving",
                        img {
                            src: "{image_path(b_file)}",
                            alt: "{b_alt}",
                            "aria-hidden": "true",
                            draggable: false,
                        }
                    }
                }
                MediaFrame { key: "{i}", size: image_size(file).into(), class: before.map(|_| "media-arriving".to_owned()),
                    img {
                        src: "{src}",
                        alt: "{alt}",
                        loading: "lazy",
                        draggable: false,
                    }
                }
            }
        }
        GalleryFooter { index: i, total, caption: caption.to_owned() }
    }
}

/// The two filter rows above the guides, in the app's chip-row anatomy: the
/// "Search" label and the search box with the shared clear button, then the
/// "Tag" label and a chip per tag. Search and tag narrow the same list.
#[component]
fn GuideFilter(query: Signal<String>, selected: Signal<Option<&'static str>>) -> Element {
    rsx! {
        // A tag or a search settles the guides into place (`crate::settle`).
        div { class: "guide-filter guide-filter-rows", "data-settle": "",
            div { class: "chip-row",
                CompactField {
                    id: "guide-search",
                    label: "Search",
                    aria_label: "Search guides",
                    class: "guide-search-input",
                    value: query(),
                    clear_label: "Clear search",
                    on_input: move |typed| query.set(typed),
                    on_clear: move |()| query.set(String::new()),
                }
            }
            div { class: "chip-row guide-filter-tags",
                span { class: "chip-row-label", "Tag" }
                button {
                    class: if selected().is_none() { "chip selected" } else { "chip" },
                    onclick: move |_| selected.set(None),
                    "All"
                }
                for tag in guides::TAGS.iter().copied() {
                    button {
                        class: if selected() == Some(tag) { "chip selected" } else { "chip" },
                        onclick: move |_| {
                            if selected() == Some(tag) {
                                selected.set(None);
                            } else {
                                selected.set(Some(tag));
                            }
                        },
                        "{tag}"
                    }
                }
            }
        }
    }
}

/// A guide's tags as info chips.
fn tag_chips(guide: &'static Guide, class: &'static str) -> Element {
    rsx! {
        div { class,
            for t in guide.tags.iter().copied() {
                span { class: "tag", "{t}" }
            }
        }
    }
}

/// A guide's tags as info chips, each linking to `index`, the host's
/// guides index, filtered to that tag.
fn tag_links(guide: &'static Guide, class: &'static str, index: &str) -> Element {
    rsx! {
        div { class,
            for t in guide.tags.iter().copied() {
                Link {
                    to: format!("{index}{}", IndexFilter { tag: Some(t), query: String::new() }.to_search()),
                    class: "tag",
                    "{t}"
                }
            }
        }
    }
}

/// A script that puts `search` (an [`IndexFilter::to_search`], percent-encoded
/// so it needs no quoting beyond its quotes) as the page address's query,
/// keeping the path, the hash and the history entry.
#[must_use]
pub fn replace_search_js(search: &str) -> String {
    format!(
        "history.replaceState(history.state, '', location.pathname + '{search}' + location.hash);"
    )
}

/// The guides index: the page's heading (left to the header bar where that
/// carries it, [`TitleInHeader`](crate::TitleInHeader)), the filter row, and a row per
/// guide that passes it, each linking to `href` of its slug. With none, a
/// line saying so and a button that clears the filter.
///
/// The filter lives in the page address's query ([`IndexFilter`]): the index
/// opens on the one there, so Back from a guide and a shared link both show
/// the same list, and each change replaces it in place. The search reads each
/// guide as `surface` shows it (the app's text unless told otherwise).
#[component]
pub fn GuideIndex(
    href: Callback<&'static str, String>,
    #[props(default)] surface: Surface,
    /// Leaves the "Guides" h1 to the host, which draws the shared page title above the index.
    #[props(default)]
    host_titled: bool,
) -> Element {
    let mut selected = use_signal(|| Option::<&'static str>::None);
    let mut query = use_signal(String::new);
    // Whether the address's filter is read yet; until then nothing is written over it.
    let mut read = use_signal(|| false);
    use_effect(move || {
        spawn(async move {
            if let Ok(search) = document::eval("return location.search")
                .join::<String>()
                .await
            {
                let filter = IndexFilter::from_search(&search);
                selected.set(filter.tag);
                query.set(filter.query);
            }
            read.set(true);
        });
    });
    use_effect(move || {
        let search = IndexFilter {
            tag: selected(),
            query: query(),
        }
        .to_search();
        if read() {
            document::eval(&replace_search_js(&search));
        }
    });
    let hits = guides::hits(selected(), &query(), surface);
    let typed = query().trim().to_owned();
    let in_header = use_title_in_header() || host_titled;
    rsx! {
        div { class: "guide-index-head",
            if !in_header {
                h1 { "Guides" }
            }
        }
        GuideFilter { query, selected }
        if hits.is_empty() {
            div { class: "guide-empty",
                p {
                    match (selected(), typed.is_empty()) {
                        (_, true) => rsx! { "No guides match that tag." },
                        (Some(tag), false) => rsx! { "No {tag} guides match \u{201c}{typed}\u{201d}." },
                        (None, false) => rsx! { "No guides match \u{201c}{typed}\u{201d}." },
                    }
                }
                button {
                    class: "btn-action",
                    onclick: move |_| {
                        query.set(String::new());
                        selected.set(None);
                    },
                    "Clear search"
                }
            }
        }
        div { class: "guide-list", "data-settle-scope": "",
            for (i , g) in hits.into_iter().enumerate() {
                Link {
                    key: "{g.slug}",
                    "data-settle-key": "{g.slug}",
                    to: href(g.slug),
                    class: "guide-card guide-card-in",
                    style: "animation-delay: {i.min(DEAL_STAGGER_CAP).saturating_mul(DEAL_STAGGER_MS)}ms;",
                    h2 { "{g.title}" }
                    p { class: "card-summary", "{g.summary}" }
                    {tag_chips(g, "guide-tags")}
                }
            }
        }
    }
}

/// One guide: its article (the title as the page's `h1`, its tags and
/// its text), with its screenshots in an "In the app" gallery beside it
/// when it has any (after its title, tags and lead on a phone), then its related guides, each
/// linking to `href` of its slug. Each tag links to `index`, the host's
/// guides index, filtered to that tag. The text and screenshots are the ones
/// `surface` shows (the app's unless told otherwise).
#[component]
pub fn GuideArticle(
    guide: &'static Guide,
    href: Callback<&'static str, String>,
    index: String,
    #[props(default)] surface: Surface,
) -> Element {
    let shots = guides::shots(guide, surface);
    let related: Vec<&'static Guide> = guides::related(guide).collect();
    let title = rsx! {
        div { class: "with-hint",
            h1 { class: "guide-title", "{guide.title}" }
            ScreenHintButton {}
        }
    };
    let article = rsx! {
        div { class: "guide-content section",
            // Beside a gallery the title heads the whole page instead.
            if shots.is_empty() {
                {title.clone()}
            }
            {tag_links(guide, "guide-title-tags", &index)}
            for block in guide.blocks_on(surface) {
                {text_block(block, href)}
            }
        }
    };
    rsx! {
        if shots.is_empty() {
            {article}
        } else {
            div { class: "guide-with-gallery",
                {title}
                section { class: "guide-gallery-col",
                    h2 { "In the app" }
                    GuideGallery { shots }
                }
                {article}
            }
        }
        if !related.is_empty() {
            section { class: "guide-related section",
                h2 { "Related guides" }
                div { class: "guide-related-list",
                    for rg in related {
                        Link { to: href(rg.slug), class: "guide-related-link", "{rg.title}" }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
// The test site's Routable derive builds each `String` field's parse error
// from an `Infallible`, which rustc reads as an unreachable call; the derive's
// items sit beside the enum, so only a module-level expect reaches them.
#[expect(
    unreachable_code,
    reason = "Routable's derive wraps String fields' Infallible parse errors"
)]
mod tests {
    use super::*;

    /// The filter row's HTML with `typed` in the search box.
    fn filter_html(typed: &'static str) -> String {
        #[component]
        fn Host(typed: &'static str) -> Element {
            let query = use_signal(|| typed.to_owned());
            let selected = use_signal(|| None);
            rsx! {
                GuideFilter { query, selected }
            }
        }
        let mut dom = VirtualDom::new_with_props(Host, HostProps { typed });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_filter_labels_in_plain_text_and_clears_through_the_shared_wrap() {
        let empty = filter_html("");
        assert!(
            empty.contains(r#"<label class="chip-row-label" for="guide-search">Search<"#),
            "{empty}"
        );
        assert!(empty.contains(r#"class="input-clear-wrap""#), "{empty}");
        assert!(!empty.contains("guide-search-clear"), "{empty}");
        assert!(!empty.contains("placeholder"), "{empty}");
        let typed = filter_html("mana");
        assert!(typed.contains("input-clear-wrap has-text"), "{typed}");
        assert!(typed.contains(r#"aria-label="Clear search""#), "{typed}");
    }

    /// A host site's routes: its index draws the [`Page`] in context, and
    /// each guide sits under `/base/`.
    #[derive(Clone, PartialEq, Routable)]
    enum Site {
        #[route("/")]
        Index {},
        #[route("/base/:slug")]
        Base { slug: String },
    }

    #[component]
    fn Index() -> Element {
        match consume_context::<Page>() {
            Page::List => rsx! {
                GuideIndex { href: |slug| Site::Base { slug: String::from(slug) }.to_string() }
            },
            Page::Article(guide) => rsx! {
                GuideArticle {
                    guide,
                    href: |slug| Site::Base { slug: String::from(slug) }.to_string(),
                    index: "/".to_owned(),
                }
            },
        }
    }

    #[component]
    fn Base(slug: String) -> Element {
        rsx! { "{slug}" }
    }

    /// What the host's index draws.
    #[derive(Clone, Copy)]
    enum Page {
        List,
        Article(&'static Guide),
    }

    /// The host site's index HTML, drawing `page`.
    fn html(page: Page) -> String {
        fn app() -> Element {
            dioxus::history::provide_history_context(std::rc::Rc::new(
                dioxus::history::MemoryHistory::with_initial_path("/"),
            ));
            rsx! { Router::<Site> {} }
        }
        let mut dom = VirtualDom::new(app);
        dom.provide_root_context(page);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_index_links_every_guide_through_the_host() {
        let page = html(Page::List);
        assert!(!page.contains("panel-card"), "the index is flat: {page}");
        for g in zwipe_core::content::guides::GUIDES {
            assert!(
                page.contains(&format!(r#"href="/base/{}""#, g.slug)),
                "{}: {page}",
                g.slug
            );
        }
    }

    #[test]
    fn a_guide_s_title_comes_first_beside_a_gallery_and_over_text_alone() {
        let guide = zwipe_core::content::guides::GUIDES
            .iter()
            .find(|g| !guides::shots(g, Surface::App).is_empty())
            .unwrap();
        let page = html(Page::Article(guide));
        let title = page.find("<h1").unwrap();
        assert_eq!(page.matches("<h1").count(), 1, "{page}");
        assert!(title < page.find("guide-gallery-col").unwrap(), "{page}");
        assert!(title < page.find("guide-content").unwrap(), "{page}");
        if let Some(guide) = zwipe_core::content::guides::GUIDES
            .iter()
            .find(|g| guides::shots(g, Surface::App).is_empty())
        {
            let page = html(Page::Article(guide));
            assert_eq!(page.matches("<h1").count(), 1, "{page}");
            assert!(
                page.find("guide-content").unwrap() < page.find("<h1").unwrap(),
                "the title stays in the reading column: {page}"
            );
        }
    }

    #[test]
    fn an_article_links_its_related_guides_through_the_host_and_its_shots_from_its_own_site() {
        let guide = zwipe_core::content::guides::GUIDES
            .iter()
            .find(|g| !g.related.is_empty() && !guides::shots(g, Surface::App).is_empty())
            .unwrap();
        let page = html(Page::Article(guide));
        assert!(page.contains("guide-with-gallery"), "{page}");
        assert!(!page.contains("panel-card"), "the article is flat: {page}");
        assert!(page.contains(r#"src="/guide-images/"#), "{page}");
        assert!(
            !page.contains(&guide_content::image_url("")),
            "no shot loads from zwipe.net: {page}"
        );
        assert!(page.contains(r#"href="/base/"#), "{page}");
        assert!(page.contains("<h1"), "{page}");
        let tag = guide.tags.first().unwrap();
        let filtered = IndexFilter {
            tag: Some(tag),
            query: String::new(),
        }
        .to_search();
        assert!(
            page.contains(&format!(r#"href="/{filtered}""#)),
            "a tag links to the index filtered to it: {page}"
        );
    }
}
