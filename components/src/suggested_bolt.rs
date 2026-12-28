//! The bolt in the Commanders swipe's dock, on the web and in the app, where a deck's Add has
//! Synergy's.

use dioxus::prelude::*;
use zwipe_ui::commander::deal;

use crate::icons::BoltIcon;

/// Lit while `on`: the pile deals the suggested order. Off, it deals by popularity.
#[component]
pub fn SuggestedBolt(on: bool, onclick: EventHandler<()>) -> Element {
    rsx! {
        button {
            class: if on { "action-dock-btn action-dock-on" } else { "action-dock-btn" },
            "aria-label": deal::SUGGESTED,
            "aria-pressed": "{on}",
            onclick: move |_| onclick.call(()),
            BoltIcon {}
        }
    }
}
