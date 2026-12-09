//! The deck's count against its format's fixed size, at the far right of a swipe screen's action dock.

use dioxus::prelude::*;

use crate::icons::{self, DockIcon};

/// The deck count while the deck loads: the divider, then a bar as wide as a Commander deck's `00/100`, so the dock keeps its width when the count lands.
#[component]
pub fn DockCountGhost() -> Element {
    rsx! {
        span { class: "action-dock-divider", "aria-hidden": "true" }
        span { class: "dock-count dock-count-ghost", "aria-hidden": "true",
            span { class: "skeleton-bar" }
        }
    }
}

/// A dock button while what decides it loads, in the button's own box with its icon hidden.
#[component]
pub fn DockButtonGhost() -> Element {
    rsx! {
        span { class: "action-dock-btn ghost-box", "aria-hidden": "true", DockIcon { path: icons::SEND } }
    }
}
