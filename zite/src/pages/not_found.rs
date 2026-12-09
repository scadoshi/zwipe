//! Catch-all 404 page.
//!
//! The deploy copies `index.html` to `404.html`, so GitHub Pages boots the
//! app shell for any unknown path and the router lands here instead of
//! dumping its raw match log. Not prerendered: catch-all segments are
//! dynamic, so `static_routes()` excludes it automatically.
//!
//! An inform-and-stop alert: deliberately a dead end, the nav is right there
//! for anyone who wants to explore.

use dioxus::prelude::*;

use crate::components::{Outcome, PageMeta};
use crate::{Footer, Nav, Route};

#[component]
pub fn NotFound(segments: Vec<String>) -> Element {
    rsx! {
        PageMeta {
            title: "Page not found",
            description: "Nothing lives at this address.",
            path: "/404",
        }
        // Keep dead paths out of search results.
        document::Meta { name: "robots", content: "noindex" }
        Nav {}
        main { id: "content", class: "page content-enter",
            Outcome {
                title: "Page not found",
                actions: rsx! {
                    Link { class: "btn-action", to: Route::Home {}, "Home" }
                },
                p {
                    "Nothing lives at this address. It may have moved with a site update, or the link may be incomplete."
                }
            }
        }
        Footer {}
    }
}
