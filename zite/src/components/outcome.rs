//! What an outcome page says: its title, the message and the way forward under it. Most sit
//! unboxed on the page color; a page asking for input puts its form in a pane over the card
//! sphere ([`OutcomeStage`]).

use components::{Feed, FeedSection, Opening, Skeleton, SkeletonBar};
use dioxus::prelude::*;

use crate::Footer;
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
                    h1 { class: "page-title", "{title}" }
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

/// The page's `main` and footer around `children`. While `staged` (the page is asking for input)
/// they sit in a pane centered over the card sphere, as the web app's sign-in screens do; a plain
/// message reads on the page color in the reading column. The sphere sits outside `main`, whose
/// entrance animates a transform that would otherwise pin the fixed sphere to the content instead
/// of the window.
#[component]
pub(crate) fn OutcomeStage(staged: bool, children: Element) -> Element {
    if staged {
        rsx! {
            Opening {
                main { id: "content", class: "page content-enter auth-stage",
                    div { class: "auth-pane", {children} }
                }
                Footer {}
            }
        }
    } else {
        rsx! {
            main { id: "content", class: "page content-enter", {children} }
            Footer {}
        }
    }
}
