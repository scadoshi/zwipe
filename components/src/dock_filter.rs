//! A dock's filter button with its reset: the kit's funnel, and left of it an x that clears the
//! filter while one is on.

use dioxus::core::Task;
use dioxus::prelude::*;
use zwipe_ui::screens::deck_cards::RESET_FILTER;

use crate::DockAction;
use crate::dock_count::DockButtonGhost;
use crate::entry_ease::{EntryPhase, use_entries};
use crate::sleep::sleep_ms;

/// The reset's x, as an SVG path in the dock icons' box.
const RESET_ICON: &str = "M6 6l12 12M18 6L6 18";

/// How long the x's slot stays open and takes every press after the last press on it, in
/// milliseconds: the usual double-click window.
const HOLD_MS: u32 = 500;

/// The filter button of a screen's dock: the funnel, its `dot` while a filter or a sort is on,
/// and, left of it while `active`, the x that calls `on_reset`.
///
/// `active` is whether a filter is on, which a sort alone is not; `on_reset` clears the filter and
/// loads the pile or list again. Both are required, so no dock leaves the x out. The x eases in
/// from behind the funnel and back over [`ENTRY_MS`](crate::ENTRY_MS), its gap with it, so the
/// buttons left of it slide and the funnel stays put.
///
/// A press on the x calls `on_reset` once and fades it, but its slot stays as wide for half
/// a second and takes the presses that follow, each of which does nothing but start the wait
/// over. So the rest of a double click never lands on the button that slides into its place, or
/// on the card behind it. A filter cleared elsewhere closes the slot at once.
///
/// While `ghost`, both buttons are the dock's loading ghosts in the same places. A swipe dock
/// ghosts this way instead of drawing [`DockButtonGhost`]s of its own, since clearing a filter
/// loads the pile again and the x has to stay mounted to ease out.
#[component]
pub fn DockFilter(
    label: &'static str,
    dot: bool,
    active: bool,
    #[props(default)] ghost: bool,
    onclick: EventHandler<()>,
    on_reset: EventHandler<()>,
) -> Element {
    let mut hold = use_signal(|| None::<Task>);
    let held = hold.read().is_some();
    let press = move |()| {
        let running = hold.take();
        let first = running.is_none();
        if let Some(wait) = running {
            wait.cancel();
        }
        hold.set(Some(spawn(async move {
            sleep_ms(HOLD_MS).await;
            hold.set(None);
        })));
        if first {
            on_reset.call(());
        }
    };
    let resets = use_entries(if active || held {
        vec![("reset".to_owned(), ())]
    } else {
        Vec::new()
    });
    rsx! {
        div { class: "dock-filter",
            for entry in resets {
                {
                    let leaving = entry.phase == EntryPhase::Leaving;
                    let pressed = held && !active;
                    rsx! {
                        div {
                            key: "{entry.key}",
                            class: "dock-reset",
                            "data-entering": (entry.phase == EntryPhase::Entering).then_some("true"),
                            "data-pressed": pressed.then_some("true"),
                            "data-leaving": leaving.then_some("true"),
                            inert: leaving.then_some("true"),
                            // A pressed x stays the button while the pile loads, so it keeps
                            // taking presses and the focus.
                            if ghost && !pressed {
                                DockButtonGhost {}
                            } else {
                                DockAction { label: RESET_FILTER, icon: RESET_ICON, onclick: press }
                            }
                        }
                    }
                }
            }
            if ghost {
                DockButtonGhost {}
            } else {
                orangui::DockFilter { label, dot, onclick: move |()| onclick.call(()) }
            }
        }
    }
}
