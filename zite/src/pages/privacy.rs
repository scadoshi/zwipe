use ::components::{ExternalLink, Feed, FeedSection};
use dioxus::prelude::*;
use zwipe_core::legal::{PRIVACY_INTRO_HTML, PRIVACY_LAST_UPDATED, PRIVACY_POLICY_HTML};

use crate::components::PageMeta;
use crate::{DISCORD_URL, Footer, Nav, SUPPORT_EMAIL};

/// Splits the shared policy HTML into one fragment per `<h2>` heading, one
/// section of the feed each. The leading `<h2>` is re-attached to every chunk.
fn privacy_sections() -> Vec<String> {
    PRIVACY_POLICY_HTML
        .split("<h2>")
        .map(str::trim)
        .filter(|chunk| !chunk.is_empty())
        .map(|chunk| format!("<h2>{chunk}"))
        .collect()
}

#[component]
pub fn Privacy() -> Element {
    rsx! {
        PageMeta {
            title: "Privacy policy",
            description: "Zwipe privacy policy: what data is collected, how it's used, and your rights.",
            path: "/privacy/",
        }
        Nav { title: "Privacy policy" }
        main { id: "content", class: "page content-enter",
            Feed { FeedSection {
                h1 { class: "page-title", "Privacy policy" }
                p { span { class: "stat-chip stat-chip-info", "Last updated {PRIVACY_LAST_UPDATED}" } }
                div { dangerous_inner_html: PRIVACY_INTRO_HTML }
            }
            for section in privacy_sections() {
                FeedSection { div { class: "privacy-section", dangerous_inner_html: section } }
            }
            FeedSection {
                h2 { "Contact" }
                p {
                    "Questions or requests? Email "
                    a { href: "mailto:{SUPPORT_EMAIL}", "{SUPPORT_EMAIL}" }
                    " or join the "
                    ExternalLink { href: "{DISCORD_URL}", "Discord" }
                    " for support."
                }
            }
        } }
        Footer {}
    }
}
