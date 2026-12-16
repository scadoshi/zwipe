//! The page for a path no route matches: zite's dead end, under the nav
//! the user would see anyway, so the way on is right there. A shared deck's
//! link that no longer opens a deck ends the same way in its own words, and
//! so does a deck route whose deck the server doesn't have.

use dioxus::prelude::*;
use zwipe_client::ClientError;

use crate::inbound::shell::ScreenFrame;

/// A path no route matches, said as zite says it.
#[component]
pub fn NotFound(segments: Vec<String>) -> Element {
    let _ = segments;
    rsx! {
        ScreenFrame { title: "Page not found",
            div { class: "screen-content",
                DeadEnd {
                    line: "Nothing lives at this address. It may have moved with a site update, or the link may be incomplete.",
                }
            }
        }
    }
}

/// A deck the server doesn't have, the same on every deck route (the deck, Add, Remove, Edit,
/// Import, Export): its own title and a line, the nav over it the way on.
#[component]
pub(crate) fn DeckMissing() -> Element {
    rsx! {
        ScreenFrame { title: DECK_MISSING_TITLE,
            div { class: "screen-content",
                DeadEnd {
                    line: "There's no deck at this address. It may have been deleted, or the link may be incomplete.",
                }
            }
        }
    }
}

/// Whether a deck fetch failed because the server has no such deck, for
/// [`Authed::try_run_field`](crate::inbound::chrome::authed::Authed::try_run_field): the screen
/// shows [`DeckMissing`] instead of a toast.
pub(crate) fn deck_missing(e: &ClientError) -> bool {
    matches!(e, ClientError::NotFound(_))
}

/// The missing deck's title.
const DECK_MISSING_TITLE: &str = "Deck not found";

/// A dead end's one `line` of copy, under the title its [`ScreenFrame`] draws (in the page on a
/// wide window, in the header on a phone) and on the title's left edge. The nav over it is the
/// way on, so it adds no button of its own.
#[component]
pub(crate) fn DeadEnd(line: &'static str) -> Element {
    rsx! {
        div { class: "web-dead-end content-enter",
            p { class: "web-dead-end-line", "{line}" }
        }
    }
}
