//! Swipe feedback on the dock: while a card is dragged, the arrow button for the way it leans
//! closes a ring around itself by how far the drag has gone toward the commit distance, and when
//! the card goes, that button lights in its action's color in a short pulse. Nothing is drawn on
//! the card itself.

use dioxus::prelude::*;

use crate::icons::DockIcon;
use crate::swipe_labels::{Tone, tone_of};
use crate::swipe_stack::{Swipe, SwipeControl, SwipeRoute};

/// How many steps a lean's share moves in, so a drag closes its button's ring in at most this
/// many changes on its way to the commit distance.
const LEAN_STEPS: f64 = 20.0;

/// A drag leaning toward `swipe`, `share` of the way to its commit distance (0 to 1, in steps of
/// a twentieth).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lean {
    /// The way the drag leans.
    pub swipe: Swipe,
    /// How far toward the commit distance it has gone.
    pub share: f64,
}

impl Lean {
    /// The lean of a drag of `(dx, dy)` pixels on a stack that commits at `commit` pixels: the
    /// longer axis decides the way; a drag still short of the first step has none.
    #[must_use]
    pub fn of_drag(dx: f64, dy: f64, commit: f64) -> Option<Self> {
        let (swipe, along) = if dx.abs() >= dy.abs() {
            (if dx >= 0.0 { Swipe::Right } else { Swipe::Left }, dx.abs())
        } else {
            (if dy < 0.0 { Swipe::Up } else { Swipe::Down }, dy.abs())
        };
        let share = (along / commit * LEAN_STEPS).floor().min(LEAN_STEPS) / LEAN_STEPS;
        (share > 0.0).then_some(Self { swipe, share })
    }
}

/// The swipes' buttons, one per `(swipe, label)` in `buttons`, each its arrow, and its label and key when `labeled`. They
/// route as the arrow keys do ([`SwipeControl::route`]); down is off while `can_undo` says there is
/// nothing to undo. An enabled one rings from `control`'s lean, and pulses when its swipe fires.
/// While `ghost`, each is its own box with its arrow and label hidden, and does nothing.
#[component]
pub fn SwipeArrows(
    control: SwipeControl,
    buttons: Vec<(Swipe, &'static str)>,
    #[props(default)] right_tone: Tone,
    card_on_top: bool,
    on_undo: EventHandler<()>,
    #[props(default = true)] can_undo: bool,
    #[props(default = true)] labeled: bool,
    #[props(default)] ghost: bool,
) -> Element {
    let lean = control.leaning();
    let ghosted = if ghost { " ghost-box" } else { "" };
    let fired = control.fired();
    rsx! {
        for (swipe, label) in buttons {
            {
                let off = ghost
                    || SwipeRoute::of(swipe, card_on_top) == SwipeRoute::Ignore
                    || (swipe == Swipe::Down && !can_undo);
                let share = lean.filter(|l| l.swipe == swipe && !off).map(|l| l.share);
                let leaning = if share.is_some() { " swipe-lean" } else { "" };
                let flash = match fired {
                    Some((s, odd)) if s == swipe => if odd { " swipe-fire-b" } else { " swipe-fire-a" },
                    _ => "",
                };
                rsx! {
                    button {
                        key: "{label}",
                        class: "action-dock-btn swipe-dock-btn{leaning}{flash}{ghosted}",
                        "aria-hidden": ghost.then_some("true"),
                        "data-tone": tone_of(swipe, right_tone).attr(),
                        style: share.map(|s| format!("--sw-d: {s};")),
                        "aria-label": label,
                        "aria-keyshortcuts": labeled.then(|| swipe.key()),
                        title: labeled.then_some(label),
                        disabled: off,
                        onclick: move |_| control.route(swipe, card_on_top, on_undo),
                        span { class: "swipe-dock-arrow", DockIcon { path: swipe.arrow() } }
                        if labeled {
                            span { class: "swipe-dock-label", "{label}" }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_leans_by_its_longer_axis_in_twentieths_of_the_commit() {
        assert_eq!(
            Lean::of_drag(45.0, 10.0, 90.0),
            Some(Lean {
                swipe: Swipe::Right,
                share: 0.5
            })
        );
        assert_eq!(
            Lean::of_drag(-200.0, 0.0, 90.0),
            Some(Lean {
                swipe: Swipe::Left,
                share: 1.0
            })
        );
        assert_eq!(
            Lean::of_drag(5.0, -46.0, 90.0).map(|l| l.swipe),
            Some(Swipe::Up)
        );
        assert_eq!(
            Lean::of_drag(0.0, 30.0, 100.0),
            Some(Lean {
                swipe: Swipe::Down,
                share: 0.3
            })
        );
        assert_eq!(Lean::of_drag(4.0, 1.0, 90.0), None);
    }

    fn arrows(lean: Option<Lean>, fired: Option<(Swipe, bool)>) -> String {
        #[component]
        fn Host(lean: Option<Lean>, fired: Option<(Swipe, bool)>) -> Element {
            let control = crate::swipe_stack::use_swipe_control();
            use_hook(|| control.set_feedback(lean, fired));
            rsx! {
                SwipeArrows {
                    control,
                    buttons: vec![(Swipe::Left, "Skip"), (Swipe::Right, "Add")],
                    card_on_top: true,
                    on_undo: |()| {},
                    labeled: false,
                }
            }
        }
        let mut dom = VirtualDom::new_with_props(Host, HostProps { lean, fired });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn only_the_leaned_button_rings_and_the_fired_one_pulses() {
        let html = arrows(
            Some(Lean {
                swipe: Swipe::Right,
                share: 0.6,
            }),
            None,
        );
        assert!(
            html.contains("swipe-lean\" data-tone=\"success\" style=\"--sw-d: 0.6;"),
            "{html}"
        );
        assert_eq!(html.matches("swipe-lean").count(), 1);
        assert!(!html.contains("swipe-dock-label"));
        let html = arrows(None, Some((Swipe::Left, true)));
        assert!(html.contains("swipe-dock-btn swipe-fire-b\" data-tone=\"skip\""));
        assert!(
            !html.contains("aria-keyshortcuts"),
            "no keys on an arrows-only dock"
        );
        assert!(!html.contains("swipe-lean") && !html.contains("--sw-d"));
    }
}
