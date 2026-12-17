use ::components::{Feed, FeedSection, LinkButton};
use dioxus::prelude::*;

use crate::components::PageMeta;
use crate::{Footer, Nav};

const STRIPE_URL: &str = "https://buy.stripe.com/5kQdRa5tUeNm9pd8BY9Zm00";
const BMC_URL: &str = "https://buymeacoffee.com/scadoshi";
const GITHUB_SPONSORS_URL: &str = "https://github.com/sponsors/scadoshi";

/// The page asking for support: an intro, then each option as a section.
#[component]
pub fn Contribute() -> Element {
    rsx! {
        PageMeta {
            title: "Contribute",
            description: "Support Zwipe via Stripe, Buy Me a Coffee, or GitHub Sponsors. It goes to server costs and development.",
            path: "/contribute/",
        }
        Nav { title: "Contribute" }
        main { id: "content", class: "page content-enter",
            Feed {
                FeedSection {
                    h1 { class: "page-title", "Contribute" }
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
                    place: "with Stripe",
                }
                Channel {
                    eyebrow: "One-time",
                    title: "Buy Me a Coffee",
                    summary: "Quick one-off support through Buy Me a Coffee.",
                    href: BMC_URL,
                    place: "on Buy Me a Coffee",
                }
                Channel {
                    eyebrow: "Recurring",
                    title: "GitHub Sponsors",
                    summary: "Recurring monthly support via GitHub Sponsors.",
                    href: GITHUB_SPONSORS_URL,
                    place: "on GitHub Sponsors",
                }
            }
        }
        Footer {}
    }
}

/// One way to give, drawn as the kit's `FeedChannel` is: its section, the line on it and a
/// Contribute button. The button's name ends with `place` for screen readers and link lists, so
/// the three buttons don't all read "Contribute".
#[component]
fn Channel(
    eyebrow: &'static str,
    title: &'static str,
    summary: &'static str,
    href: &'static str,
    place: &'static str,
) -> Element {
    rsx! {
        FeedSection { eyebrow: eyebrow.to_owned(), title: title.to_owned(),
            p { "{summary}" }
            LinkButton { href,
                "Contribute"
                span { class: "sr-only", " {place}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_button_names_where_it_goes() {
        let mut dom = VirtualDom::new(|| {
            rsx! {
                Channel {
                    eyebrow: "One-time",
                    title: "Stripe",
                    summary: "Pay what you want.",
                    href: STRIPE_URL,
                    place: "with Stripe",
                }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains(r#">Contribute<span class="sr-only"> with Stripe</span>"#),
            "{html}"
        );
    }
}
