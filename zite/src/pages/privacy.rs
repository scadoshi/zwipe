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
        Nav {}
        main { id: "content", class: "page about-page content-enter",
            section { class: "about-header",
                h1 { "Privacy policy" }
                p { class: "about-kind", "Last updated {PRIVACY_LAST_UPDATED}" }
                div { dangerous_inner_html: PRIVACY_INTRO_HTML }
            }
            for section in privacy_sections() {
                section { class: "about-section privacy-section", dangerous_inner_html: section }
            }
            section { class: "about-section privacy-section",
                h2 { "Contact" }
                p {
                    "Questions or requests? Email "
                    a { href: "mailto:{SUPPORT_EMAIL}", "{SUPPORT_EMAIL}" }
                    " or join the "
                    a { href: "{DISCORD_URL}", "Discord" }
                    " for support."
                }
            }
        }
        Footer {}
    }
}
