//! The deck's count against its format's fixed size, at the far right of a swipe screen's action dock.

use dioxus::prelude::*;
use zwipe_ui::deck_signals::DeckFill;

/// `97/100` after a divider, the dock's last item. It takes the dock's text color, and the warning color within [`NEAR_FULL`](zwipe_ui::deck_signals::NEAR_FULL) of the size or past it. A host shows it only when the format has a fixed size.
#[component]
pub fn DockCount(fill: DeckFill) -> Element {
    let class = if fill.is_near() {
        "dock-count dock-count-near"
    } else {
        "dock-count"
    };
    rsx! {
        span { class: "action-dock-divider" }
        span { class, "aria-label": "Deck size {fill.label()}", "{fill.label()}" }
    }
}
