//! zwipe.net's footer, which the web app draws too.

use chrono::{Datelike, Local};
use dioxus::prelude::*;
use orangui::icons::ExternalArrow;

/// The footer: the copyright and `children` (the host's links, plain
/// text) in one centered row, then the Scryfall credit and the
/// Fan Content notice as one note across the footer's width. `class` adds
/// the host's own classes to the footer.
///
/// `built` is the year of the host's build, and the first render shows it, so a
/// prerendered page hydrates. After mount the copyright shows the reader's year,
/// or `built` when their clock is behind it.
///
/// The note's links leave the site, so
/// each opens in a new tab and ends in the arrow; a host's own leaving link
/// does the same through [`ExternalLink`].
#[component]
pub fn SiteFooter(
    built: i32,
    #[props(default)] class: Option<String>,
    children: Element,
) -> Element {
    let mut year = use_signal(|| built);
    use_effect(move || year.set(copyright_year(built, current_year())));
    let class = class.map_or_else(
        || "site-footer content-enter-delayed".to_owned(),
        |extra| format!("site-footer content-enter-delayed {extra}"),
    );
    rsx! {
        footer { class,
            div { class: "site-footer-row",
                p { class: "site-footer-copyright", "© {year} Zwipe" }
                div { class: "footer-links", {children} }
            }
            p { class: "site-footer-note",
                "Card data and images from "
                ExternalLink { href: "https://scryfall.com", "Scryfall" }
                ". Zwipe is unofficial Fan Content permitted under the "
                ExternalLink {
                    href: "https://company.wizards.com/en/legal/fancontentpolicy",
                    "Fan Content Policy"
                }
                ". Not approved/endorsed by Wizards. Portions of the materials used are property "
                "of Wizards of the Coast. ©Wizards of the Coast LLC."
            }
        }
    }
}

/// This year by the clock and time zone of whatever runs this: the reader's in a
/// browser, the build machine's in a prerender.
#[must_use]
pub fn current_year() -> i32 {
    Local::now().year()
}

/// The year the copyright shows: the reader's, or the build's when the reader's
/// clock is behind it.
fn copyright_year(built: i32, reader: i32) -> i32 {
    built.max(reader)
}

/// A link that leaves the site, in the footer or in a page's text: it opens
/// in a new tab and ends in the arrow.
#[component]
pub fn ExternalLink(href: String, children: Element) -> Element {
    rsx! {
        a { href, target: "_blank", rel: "noopener noreferrer", {children} ExternalArrow {} }
    }
}

/// The kit's `LinkButton` for a button that leaves the site: the same filled squircle, words and
/// arrow, but opening in a new tab as [`ExternalLink`] does. The kit's own button carries no
/// `target`, so a button that must open a new tab is this one.
#[component]
pub fn ExternalLinkButton(href: String, children: Element) -> Element {
    rsx! {
        a { class: "link-btn", href, target: "_blank", rel: "noopener noreferrer",
            {children}
            ExternalArrow {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::time;

    use super::*;

    /// The footer of a build from the year `built`: as first rendered, and once mounted.
    async fn first_and_mounted(built: i32) -> [String; 2] {
        #[component]
        fn Host(built: i32) -> Element {
            rsx! { SiteFooter { built } }
        }
        let mut dom = VirtualDom::new_with_props(Host, HostProps { built });
        dom.rebuild_in_place();
        let first = dioxus_ssr::render(&dom);
        while time::timeout(Duration::from_millis(50), dom.wait_for_work())
            .await
            .is_ok()
        {
            dom.render_immediate(&mut dioxus::dioxus_core::NoOpMutations);
        }
        [first, dioxus_ssr::render(&dom)]
    }

    #[test]
    fn the_copyright_follows_the_readers_year() {
        assert_eq!(copyright_year(2027, 2027), 2027, "the year of the build");
        assert_eq!(copyright_year(2027, 2028), 2028, "the next January");
        assert_eq!(copyright_year(2027, 2040), 2040, "years without a build");
    }

    #[test]
    fn a_clock_behind_the_build_shows_the_builds_year() {
        assert_eq!(copyright_year(2027, 2026), 2027, "a year slow");
        assert_eq!(copyright_year(2027, 1970), 2027, "a clock that was reset");
    }

    #[tokio::test]
    async fn the_first_render_is_the_builds_year_and_the_mounted_page_the_readers() {
        let [first, mounted] = first_and_mounted(2001).await;
        assert!(first.contains("© 2001 Zwipe"), "{first}");
        let now = format!("© {} Zwipe", current_year());
        assert!(mounted.contains(&now), "{mounted}");
    }

    #[tokio::test]
    async fn a_mounted_page_never_goes_below_its_builds_year() {
        let [first, mounted] = first_and_mounted(9000).await;
        assert!(first.contains("© 9000 Zwipe"), "{first}");
        assert_eq!(mounted, first, "the clock here is behind that build");
    }

    #[test]
    fn the_shared_legal_links_draw_the_arrow_the_apps_draw() {
        let mut dom = VirtualDom::new(|| rsx! { ExternalArrow {} });
        dom.rebuild_in_place();
        let arrow = dioxus_ssr::render(&dom);
        for html in [
            zwipe_core::legal::SCRYFALL_CREDIT_HTML,
            zwipe_core::legal::FAN_CONTENT_HTML,
            zwipe_core::legal::PRIVACY_INTRO_HTML,
            zwipe_core::legal::PRIVACY_POLICY_HTML,
        ] {
            assert!(html.contains(&arrow), "{arrow}\n{html}");
        }
    }

    #[test]
    fn an_external_button_is_the_kits_button_in_a_new_tab() {
        fn kit() -> Element {
            rsx! { orangui::LinkButton { href: "https://example.com", "Go" } }
        }
        fn ours() -> Element {
            rsx! { ExternalLinkButton { href: "https://example.com", "Go" } }
        }
        let render = |app: fn() -> Element| {
            let mut dom = VirtualDom::new(app);
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        };
        let (kit, ours) = (render(kit), render(ours));
        assert!(ours.contains(r#"target="_blank""#), "{ours}");
        assert!(ours.contains(r#"rel="noopener noreferrer""#), "{ours}");
        let strip = |html: &str| {
            html.replace(r#" target="_blank""#, "")
                .replace(r#" rel="noopener noreferrer""#, "")
        };
        assert_eq!(strip(&ours), kit);
    }
}
