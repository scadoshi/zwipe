use ::components::icons::ExternalArrow;
use dioxus::prelude::*;

use crate::components::PageMeta;
use crate::{Footer, Nav};

/// One way to give: how often it recurs, a line on it, and where it goes.
struct Channel {
    name: &'static str,
    cadence: &'static str,
    line: &'static str,
    href: &'static str,
}

const CHANNELS: [Channel; 3] = [
    Channel {
        name: "Stripe",
        cadence: "One-time",
        line: "Pay what you want. No account required.",
        href: "https://buy.stripe.com/5kQdRa5tUeNm9pd8BY9Zm00",
    },
    Channel {
        name: "Buy Me a Coffee",
        cadence: "One-time",
        line: "Quick one-off support through Buy Me a Coffee.",
        href: "https://buymeacoffee.com/scadoshi",
    },
    Channel {
        name: "GitHub Sponsors",
        cadence: "Monthly",
        line: "Recurring monthly support via GitHub Sponsors.",
        href: "https://github.com/sponsors/scadoshi",
    },
];

/// The page asking for support, laid out as the portfolio's: an intro, then
/// each channel as its cadence, a line, and a button named for the service.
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
            for channel in CHANNELS {
                section { key: "{channel.name}", class: "about-section",
                    p { class: "about-kind", "{channel.cadence}" }
                    p { "{channel.line}" }
                    a { class: "link-btn", href: channel.href, "{channel.name}" ExternalArrow {} }
                }
            }
        }
        Footer {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_channel_is_a_distinct_https_link() {
        let mut names: Vec<&str> = CHANNELS.iter().map(|c| c.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), CHANNELS.len(), "a service appears twice");
        for channel in CHANNELS {
            assert!(channel.href.starts_with("https://"), "{}", channel.name);
        }
    }
}
