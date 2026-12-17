//! Show more's ghost rows on a card list, which [`MoreGhosts`] steps through: the rows' skeleton
//! easing in under the list while Show more's next rows are on their way, then fading under them.

use dioxus::prelude::*;
use zwipe_ui::commander::more_ghosts::{GHOST_ROWS, MoreGhosts};

use crate::CardRowGhost;

/// Show more's ghost rows, drawn between a list's held rows and the rows Show more dealt while
/// `ghosts` is drawn. Each row is a [`CardRowGhost`], the loaded row's own panel and shapes, so
/// the rows Show more deals land where their ghosts were. `on_animation_end` hears the name of
/// each animation that ends on them, for the model that steps them. Hidden from screen readers,
/// which hear the rows themselves.
#[component]
pub fn MoreGhostRows(ghosts: MoreGhosts, on_animation_end: EventHandler<String>) -> Element {
    rsx! {
        div {
            class: ghosts.class(),
            "aria-hidden": "true",
            onanimationend: move |event: AnimationEvent| on_animation_end.call(event.animation_name()),
            div {
                for i in 0..GHOST_ROWS {
                    CardRowGhost { key: "{i}" }
                }
            }
        }
    }
}
