//! zwipe.net's footer, which the web app draws too.

use dioxus::prelude::*;
use orangui::icons::ExternalArrow;

/// The year the footer's copyright names.
const COPYRIGHT_YEAR: u16 = 2026;

/// The footer: the copyright and `children` (the host's links, plain
/// text) in one centered row, then the Scryfall credit and the
/// Fan Content notice as one note across the footer's width. `class` adds
/// the host's own classes to the footer. The note's links leave the site, so
/// each opens in a new tab and ends in the arrow; a host's own leaving link
/// does the same through [`ExternalLink`].
#[component]
pub fn SiteFooter(#[props(default)] class: Option<String>, children: Element) -> Element {
    let class = class.map_or_else(
        || "site-footer content-enter-delayed".to_owned(),
        |extra| format!("site-footer content-enter-delayed {extra}"),
    );
    rsx! {
        footer { class,
            div { class: "site-footer-row",
                p { class: "site-footer-copyright", "© {COPYRIGHT_YEAR} Zwipe" }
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
    use super::*;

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
