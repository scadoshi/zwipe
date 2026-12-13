//! What an outcome page says: a plain feed page on the page color, its title, the message and the
//! way forward under it. Nothing on it is boxed; only the button you act on is filled.

use components::{Feed, FeedSection, Skeleton, SkeletonBar};
use dioxus::prelude::*;

use crate::components::OpenAppGhost;

/// An outcome page's one section: `title` as the page's h1, `children` as its message, and
/// `actions` (a button or two) under them.
#[component]
pub(crate) fn Outcome(
    title: &'static str,
    #[props(default)] actions: Option<Element>,
    children: Element,
) -> Element {
    rsx! {
        div { class: "outcome",
            Feed {
                FeedSection {
                    h1 { "{title}" }
                    {children}
                    if let Some(actions) = actions {
                        div { class: "outcome-actions", {actions} }
                    }
                }
            }
        }
    }
}

/// [`Outcome`]'s ghost while the answer is out: the title, one line and the button at their own
/// sizes, so the page does not move when the outcome arrives. `label` is what the skeleton says to
/// a screen reader.
#[component]
pub(crate) fn OutcomeGhost(label: &'static str) -> Element {
    rsx! {
        div { class: "outcome",
            Feed {
                FeedSection {
                    SkeletonBar { class: "outcome-ghost-title" }
                    Skeleton { label, SkeletonBar { class: "outcome-ghost-line" } }
                    div { class: "outcome-actions", OpenAppGhost {} }
                }
            }
        }
    }
}
