//! The deck's count against its format's fixed size, at the far right of a swipe screen's action dock.

use dioxus::prelude::*;
use zwipe_ui::deck_signals::DeckFill;

use crate::icons::{self, DockIcon};

/// `97/100` after a divider, the dock's last item. A host shows it only when the format has a
/// fixed size. With `on_press` it is a dock button that opens the Deck drawer, lit while
/// `open`; without, plain text.
#[component]
pub fn DockCount(
    fill: DeckFill,
    #[props(default)] on_press: Option<EventHandler<()>>,
    #[props(default)] open: bool,
) -> Element {
    let label = fill.label();
    rsx! {
        span { class: "action-dock-divider" }
        if let Some(on_press) = on_press {
            button {
                class: if open { "action-dock-btn dock-count action-dock-on" } else { "action-dock-btn dock-count" },
                "aria-label": "Deck {label}",
                "aria-pressed": "{open}",
                onclick: move |_| on_press.call(()),
                "{label}"
            }
        } else {
            span { class: "dock-count", "aria-label": "Deck size {label}", "{label}" }
        }
    }
}

/// A [`DockCount`] while the deck loads: the divider, then a bar as wide as a Commander deck's `00/100`, so the dock keeps its width when the count lands.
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
