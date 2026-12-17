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
                }
                FeedChannel {
                    title: "Discord",
                    summary: "Talk decks with other players and follow what's shipping.",
                    href: DISCORD_URL,
                    action: "Join the Discord",
                }
                FeedSection { title: "Email",
                    p { "For account problems or anything private." }
                    a { class: "link-btn", href: "mailto:{SUPPORT_EMAIL}", "Email support" }
                }
            }
        }
        Footer {}
    }
}
