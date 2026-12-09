use ::components::LinkButton;
use dioxus::prelude::*;

use crate::components::PageMeta;
use crate::{Footer, Nav};

const STRIPE_URL: &str = "https://buy.stripe.com/5kQdRa5tUeNm9pd8BY9Zm00";
const BMC_URL: &str = "https://buymeacoffee.com/scadoshi";
const GITHUB_SPONSORS_URL: &str = "https://github.com/sponsors/scadoshi";

/// One way to give: how often it recurs, its name, a line on it and where it goes.
#[component]
fn Channel(
    eyebrow: &'static str,
    title: &'static str,
    summary: &'static str,
    href: &'static str,
) -> Element {
    rsx! {
        section { class: "about-section",
            p { class: "about-kind", "{eyebrow}" }
            h2 { "{title}" }
            p { "{summary}" }
            LinkButton { href, "Contribute" }
        }
    }
}

/// The page asking for support: an intro, then each option as a section.
#[component]
pub fn Contribute() -> Element {
    rsx! {
        PageMeta {
            title: "Contribute",
            description: "Support Zwipe via Stripe, Buy Me a Coffee, or GitHub Sponsors. It goes to server costs and development.",
            path: "/contribute/",
        }
        Nav {}
        main { id: "content", class: "page about-page content-enter",
            section { class: "about-header",
                h1 { "Contribute" }
                p {
                    "Zwipe is made by one person. If you're enjoying it, support goes straight
                    to server costs and keeps development moving."
                }
            }
            Channel {
                eyebrow: "One-time",
                title: "Stripe",
                summary: "Pay what you want. No account required.",
                href: STRIPE_URL,
            }
            Channel {
                eyebrow: "One-time",
                title: "Buy Me a Coffee",
                summary: "Quick one-off support through Buy Me a Coffee.",
                href: BMC_URL,
            }
            Channel {
                eyebrow: "Recurring",
                title: "GitHub Sponsors",
                summary: "Recurring monthly support via GitHub Sponsors.",
                href: GITHUB_SPONSORS_URL,
            }
        }
        Footer {}
    }
}
