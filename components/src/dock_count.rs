//! The deck's count against its format's fixed size, at the far right of a swipe screen's action dock.

use dioxus::prelude::*;
use zwipe_ui::deck_signals::DeckFill;

/// `97/100` after a divider, the dock's last item, in the plain text color. A host shows it only when the format has a fixed size.
#[component]
pub fn DockCount(fill: DeckFill) -> Element {
    rsx! {
        span { class: "action-dock-divider" }
        span { class: "dock-count", "aria-label": "Deck size {fill.label()}", "{fill.label()}" }
    }
}
