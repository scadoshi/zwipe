use components::{Feed, FeedChannel, FeedSection};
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
        Nav { title: "Community" }
        main { id: "content", class: "page content-enter",
            Feed {
                FeedSection {
                    h1 { class: "page-title", "Community" }
                    p { "Get help, report bugs, suggest features, and follow updates." }
                }
                FeedChannel {
                    eyebrow: "Chat",
                    title: "Discord",
                    summary: "Talk decks with other players and follow what's shipping.",
                    href: DISCORD_URL,
                    action: "Join the Discord",
                }
                FeedSection { eyebrow: "Support", title: "Email",
                    p {
                        "For account problems or anything private, email "
                        a { href: "mailto:{SUPPORT_EMAIL}", "{SUPPORT_EMAIL}" }
                        "."
                    }
                    a { class: "link-btn", href: "mailto:{SUPPORT_EMAIL}", "Email support" }
                }
            }
        }
        Footer {}
    }
}
