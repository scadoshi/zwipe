//! Full-screen blocking view shown when this build is below the server's
//! minimum supported version. Rendered by the root component in place of the
//! router: deliberately no dismiss affordance.

use components::icons;
use dioxus::prelude::*;
use zwipe_core::domain::site::WEB_BASE;

// Both platforms route through the site's /download/* so the destination is
// controlled from the site (a push) and never needs an app update. zite handles
// the actual redirect: ios -> App Store; android -> Play (a "pending" landing
// page until the public listing exists).

#[cfg(target_os = "android")]
const STORE_PATH: &str = "/download/android/";
#[cfg(target_os = "android")]
const STORE_LABEL: &str = "Open Play Store";

#[cfg(not(target_os = "android"))]
const STORE_PATH: &str = "/download/ios/";
#[cfg(not(target_os = "android"))]
const STORE_LABEL: &str = "Open App Store";

/// Blocking "Update required" screen with a link to the App Store.
#[component]
pub fn UpdateRequired() -> Element {
    rsx! {
        div { class: "screen",
            div { class: "screen-content centered content-enter",
                div { class: "update-required",
                    h1 { class: "update-required-title", "Update required" }
                    p { class: "update-required-line",
                        "This version of Zwipe is no longer supported. Update to keep building."
                    }
                    a {
                        class: "btn update-required-store",
                        href: "{WEB_BASE}{STORE_PATH}",
                        target: "_blank",
                        "{STORE_LABEL}"
                        icons::ExternalArrow {}
                    }
                }
            }
        }
    }
}
