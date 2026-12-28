//! The guides, open to everyone: the index at `/guides` and one guide at
//! `/guides/<slug>`, under the signed-in nav or the public one. They are
//! components' [`GuideIndex`] and [`GuideArticle`], the pages zwipe.net
//! draws, read as the web app shows them ([`Surface::Web`]: the web's text where a guide's
//! differs from the app's), with every guide link staying in the web app. Each page names its
//! zwipe.net twin as canonical, so search engines credit zwipe.net.

use components::hint::ContentHintDialog;
use components::{GuideArticle, GuideIndex, Remount, use_kept_scroll};
use dioxus::prelude::*;
use zwipe_core::content::Surface;
use zwipe_core::content::guides::find;
use zwipe_core::domain::site::WEB_BASE;
use zwipe_ui::guides;
use zwipe_ui::hint::guide_index;

use crate::inbound::chrome::shortcuts::ShortcutsScreen;
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;
use crate::inbound::router::Route;
use crate::inbound::shell::ScreenFrame;

/// What the index scrolls with, so Back from a guide finds it where it was.
const INDEX_SCROLLERS: [&str; 1] = [".guide-list"];

/// What a guide's page scrolls with, so Back to it finds it where it was.
const GUIDE_SCROLLERS: [&str; 1] = [".guide-page"];

/// A guide's page in the web app.
fn guide_href(slug: &'static str) -> String {
    Route::GuidePage {
        slug: slug.to_owned(),
    }
    .to_string()
}

/// The guides index's address with no filter, the bare path a filter's query is appended to.
fn guides_index() -> String {
    let index = Route::Guides { tag: None, q: None }.to_string();
    index.trim_end_matches('?').to_owned()
}

/// The zwipe.net address of the page at `path` (`/guides/` and the like),
/// the canonical copy.
fn canonical(path: &str) -> String {
    format!("{WEB_BASE}{path}")
}

/// Sets the page's one `rel=canonical` link to `href` while the screen is
/// up, and takes it out when the screen goes, so moving between guides in
/// the app never leaves two in the head.
fn use_canonical(href: &str) {
    let href = href.to_owned();
    use_effect(use_reactive!(|href| {
        document::eval(&set_canonical_js(&href));
    }));
    use_drop(|| {
        document::eval(DROP_CANONICAL_JS);
    });
}

/// A script that makes `href` the page's one canonical link. `href` is a
/// zwipe.net address built from a guide's slug, so it carries no quote.
fn set_canonical_js(href: &str) -> String {
    format!(
        "let link = document.head.querySelector('link[rel=canonical]'); if (!link) {{ link = document.createElement('link'); link.rel = 'canonical'; document.head.appendChild(link); }} link.href = '{href}';"
    )
}

/// Takes the page's canonical link out.
const DROP_CANONICAL_JS: &str =
    "document.head.querySelectorAll('link[rel=canonical]').forEach((link) => link.remove());";

/// The guides index. The route keeps its `tag` and `q` in the address, where the index reads
/// its filter from, so they need no reading here.
#[component]
pub fn Guides(tag: Option<String>, q: Option<String>) -> Element {
    drop((tag, q));
    use_canonical(&canonical("/guides/"));
    let mut hint_open = use_signal(|| false);
    // The guides are in the build, so the list is up from the first draw.
    let listed = use_signal(|| true);
    use_kept_scroll("guides scroll", &INDEX_SCROLLERS, listed.into());
    rsx! {
        // The shell draws the shared page title, as every other nav page's.
        ScreenFrame { title: guide_index::TITLE.to_owned(), on_hint: move |()| hint_open.set(true),
            div { class: "screen-content content-enter",
                div { class: "web-guides", GuideIndex { href: guide_href, surface: Surface::Web, host_titled: true } }
            }
        }
        ContentHintDialog { open: hint_open, content: guide_index::content() }
    }
}

/// The guide named `slug`, or a page saying there is none, mounted afresh for each guide.
///
/// A link from one guide to another keeps the route and changes only `slug`. Keyed on the slug,
/// the second guide starts at its top and Back finds the first where it was.
#[component]
pub fn GuidePage(slug: String) -> Element {
    rsx! {
        Remount { id: slug.clone(), Guide { slug } }
    }
}

/// [`GuidePage`] for one guide: every hook in it belongs to `slug`.
#[component]
fn Guide(slug: String) -> Element {
    let guide = find(&slug);
    let gallery = guide.is_some_and(|g| guides::shots(g, Surface::Web).len() > 1);
    use_offer_shortcuts(ShortcutsScreen::Guide { gallery });
    // The guide is in the build, so it is up from the first draw.
    let listed = use_signal(|| true);
    use_kept_scroll("guide scroll", &GUIDE_SCROLLERS, listed.into());
    use_canonical(&canonical(&guide.map_or_else(
        || "/guides/".to_owned(),
        |g| format!("/guides/{}/", g.slug),
    )));
    let Some(guide) = guide else {
        return rsx! {
            // A missing page's dead end, as a 404's.
            ScreenFrame { title: "Guide not found",
                div { class: "screen-content",
                    div { class: "web-dead-end content-enter",
                        p { class: "web-dead-end-line", "No guide has this address" }
                    }
                }
            }
        };
    };
    rsx! {
        ScreenFrame { title: guide.title, titled: true, named: true,
            div { class: "screen-content content-enter",
                div { class: "web-guides guide-page",
                    GuideArticle {
                        guide,
                        href: guide_href,
                        index: guides_index(),
                        surface: Surface::Web,
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guide_s_canonical_is_its_zwipe_net_page() {
        assert_eq!(
            canonical("/guides/filtering/"),
            format!("{WEB_BASE}/guides/filtering/")
        );
        assert_eq!(guide_href("filtering"), "/guides/filtering");
        assert_eq!(guides_index(), "/guides");
        let js = set_canonical_js(&canonical("/guides/filtering/"));
        assert!(js.contains("querySelector('link[rel=canonical]')"), "{js}");
        assert!(
            js.contains(&format!("link.href = '{WEB_BASE}/guides/filtering/'")),
            "{js}"
        );
    }
}
