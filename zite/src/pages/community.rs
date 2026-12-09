use components::icons::ExternalArrow;
use dioxus::prelude::*;

use crate::components::PageMeta;
use crate::{DISCORD_URL, Footer, Nav, SUPPORT_EMAIL};

#[component]
pub fn Community() -> Element {
    rsx! {
        PageMeta {
            title: "Community",
            description: "Get help with Zwipe, report bugs, suggest features, and follow updates on Discord or by email.",
            path: "/community/",
        }
        Nav {}
        main { id: "content", class: "page about-page content-enter",
            section { class: "about-header",
                h1 { "Community" }
                p { "Get help, report bugs, suggest features, and follow updates." }
            }
            section { class: "about-section",
                p { class: "about-kind", "Chat" }
                h2 { "Discord" }
                p { "Talk decks with other players and follow what's shipping." }
                a { class: "link-btn", href: "{DISCORD_URL}", "Join the Discord" ExternalArrow {} }
            }
            section { class: "about-section",
                p { class: "about-kind", "Support" }
                h2 { "Email" }
                p {
                    "For account problems or anything private, email "
                    a { href: "mailto:{SUPPORT_EMAIL}", "{SUPPORT_EMAIL}" }
                    "."
                }
                a { class: "link-btn", href: "mailto:{SUPPORT_EMAIL}", "Email support" ExternalArrow {} }
            }
        }
        Footer {}
    }
}
