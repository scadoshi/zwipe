//! The page for a path no route matches: zite's dead end, under the nav
//! the user would see anyway, so the way on is right there. A shared deck's
//! link that no longer opens a deck ends the same way in its own words.

use components::ScreenTitle;
use dioxus::prelude::*;

use crate::inbound::router::Route;
use crate::inbound::shell::ScreenFrame;

/// A path no route matches, said as zite says it.
#[component]
pub fn NotFound(segments: Vec<String>) -> Element {
    let _ = segments;
    rsx! {
        // The dead end names the page in its own h1.
        ScreenFrame { title: "Page not found", titled: true, named: true,
            div { class: "screen-content",
                DeadEnd {
                    title: "Page not found",
                    line: "Nothing lives at this address. It may have moved with a site update, or the link may be incomplete.",
                    onward: Some(("Go to Home", Route::Home {})),
                }
            }
        }
    }
}

/// A dead end: `title` as the page's h1, one `line` of copy under it on the title's left edge,
/// and `onward`, a link on to another page, under that. The nav over it is a way on too.
#[component]
pub(crate) fn DeadEnd(
    title: &'static str,
    line: &'static str,
    #[props(default)] onward: Option<(&'static str, Route)>,
) -> Element {
    rsx! {
        div { class: "web-dead-end content-enter",
            ScreenTitle { title }
            p { class: "web-dead-end-line", "{line}" }
            if let Some((label, to)) = onward {
                p { class: "web-dead-end-line web-dead-end-onward",
                    Link { to, "{label}" }
                }
            }
        }
    }
}
