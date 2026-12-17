//! Privacy Policy screen.
//!
//! Renders the shared policy copy from [`zwipe_core::legal`] via
//! `dangerous_inner_html` so the app and the website stay in sync. Its inline
//! links open in the in-app browser through
//! [`components::use_in_app_links`];
//! the contact line calls [`open_url::open`](crate::outbound::open_url::open)
//! directly.

use components::icons;
use dioxus::prelude::*;
use zwipe_core::domain::site::{DISCORD_URL, SUPPORT_EMAIL};
use zwipe_core::legal::{PRIVACY_INTRO_HTML, PRIVACY_LAST_UPDATED, PRIVACY_POLICY_HTML};

use crate::inbound::components::screen_header::ScreenHeader;
use crate::outbound::open_url;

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

/// Full privacy policy, reachable from the Account screen.
#[component]
pub fn PrivacyPolicy() -> Element {
    let navigator = use_navigator();

    rsx! {
        div { class: "screen",
            ScreenHeader { back: move |()| navigator.go_back(), title: "Privacy policy" }

            div { class: "screen-content content-enter",
                div { class: "privacy-content",
                    // Under the screen's title: the revision date, then the intro.
                    div { class: "privacy-section",
                        span { class: "stat-chip stat-chip-info privacy-updated", "Last updated {PRIVACY_LAST_UPDATED}" }
                        div { dangerous_inner_html: PRIVACY_INTRO_HTML }
                    }

                    for section in privacy_sections() {
                        div { class: "privacy-section", dangerous_inner_html: section }
                    }

                    div { class: "privacy-section",
                        h2 { "Contact" }
                        p {
                            "Questions or requests? Email "
                            span {
                                class: "privacy-link",
                                onclick: move |_| open_url::open(&format!("mailto:{SUPPORT_EMAIL}")),
                                "{SUPPORT_EMAIL}"
                            }
                            " or join the "
                            span {
                                class: "privacy-link",
                                onclick: move |_| open_url::open(DISCORD_URL),
                                "Discord"
                                icons::ExternalArrow {}
                            }
                            " for support."
                        }
                    }
                }
            }

        }
    }
}
