//! Swipe feedback on the dock: while a card is dragged, the arrow button for the way it leans
//! fills in its action's color by how far the drag has gone toward the commit distance, and when
//! the card goes, that button flashes. Nothing is drawn on the card itself.

use dioxus::prelude::*;

use crate::icons::DockIcon;
use crate::swipe_stack::{Swipe, SwipeControl, SwipeRoute};

/// How many steps a lean's share moves in, so a drag lights its button in at most this many
/// changes on its way to the commit distance.
const LEAN_STEPS: f64 = 20.0;

/// A share past this has the button's ink switch to the page color, over the strong fill.
const STRONG_SHARE: f64 = 0.55;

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

/// What one swipe screen calls its four swipes, as its dock buttons say them, and whether it has
/// Synergy. `up` is `None` on a screen with no up swipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwipeLabels {
    /// The right swipe.
    pub right: &'static str,
    /// The left swipe.
    pub left: &'static str,
    /// The up swipe, if the screen has one.
    pub up: Option<&'static str>,
    /// The down swipe.
    pub down: &'static str,
    /// Whether the screen has Synergy, which `s` turns on or off.
    pub synergy: bool,
    /// Whether `p` opens Printings for the card on top.
    pub printings: bool,
    /// Whether Esc goes back from the screen once nothing is open: a deck's Add and Remove.
    pub goes_back: bool,
}

impl SwipeLabels {
    /// The labels without the up swipe, for a screen that offers none.
    #[must_use]
    pub const fn without_up(self) -> Self {
        Self { up: None, ..self }
    }

    /// The screen's swipe dock: left, up, down, right, each with its label.
    #[must_use]
    pub fn buttons(self) -> Vec<(Swipe, &'static str)> {
        [
            Some((Swipe::Left, self.left)),
            self.up.map(|up| (Swipe::Up, up)),
            Some((Swipe::Down, self.down)),
            Some((Swipe::Right, self.right)),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

/// Add's swipes.
pub const ADD_LABELS: SwipeLabels = SwipeLabels {
    right: "Add",
    left: "Skip",
    up: Some("Maybeboard"),
    down: "Undo",
    synergy: true,
    printings: true,
    goes_back: true,
};

/// Remove's swipes.
pub const REMOVE_LABELS: SwipeLabels = SwipeLabels {
    right: "Remove",
    left: "Keep",
    up: Some("Move"),
    down: "Undo",
    synergy: false,
    printings: true,
    goes_back: true,
};

/// Commander swipe's swipes; a mode that saves nothing for later has no up swipe.
pub const SELECT_LABELS: SwipeLabels = SwipeLabels {
    right: "Pick",
    left: "Skip",
    up: Some("Save"),
    down: "Undo",
    synergy: false,
    printings: true,
    goes_back: false,
};

/// The color a swipe's button lights in, by its action: adding green, removing red, setting aside
/// yellow, and passing over or undoing gray.
#[must_use]
pub fn tone(swipe: Swipe, label: &str) -> &'static str {
    match (swipe, label) {
        (Swipe::Right, "Remove") => "error",
        (Swipe::Right, _) => "success",
        (Swipe::Up, _) => "warning",
        (Swipe::Left | Swipe::Down, _) => "muted",
    }
}

/// The swipes' buttons, one per `(swipe, label)` in `buttons`, each its arrow, and its label when
/// `labeled`. They route as the arrow keys do ([`SwipeControl::route`]); down is off while
/// `can_undo` says there is nothing to undo. Each lights from `control`'s lean and flashes when its
/// swipe fires.
#[component]
pub fn SwipeArrows(
    control: SwipeControl,
    buttons: Vec<(Swipe, &'static str)>,
    card_on_top: bool,
    on_undo: EventHandler<()>,
    #[props(default = true)] can_undo: bool,
    #[props(default = true)] labeled: bool,
) -> Element {
    let lean = control.leaning();
    let fired = control.fired();
    rsx! {
        for (swipe, label) in buttons {
            {
                let share = lean.filter(|l| l.swipe == swipe).map(|l| l.share);
                let lit = match share {
                    Some(s) if s > STRONG_SHARE => " swipe-lit swipe-lit-strong",
                    Some(_) => " swipe-lit",
                    None => "",
                };
                let flash = match fired {
                    Some((s, odd)) if s == swipe => if odd { " swipe-fire-b" } else { " swipe-fire-a" },
                    _ => "",
                };
                rsx! {
                    button {
                        key: "{label}",
                        class: "action-dock-btn web-swipe-dock-btn{lit}{flash}",
                        "data-tone": tone(swipe, label),
                        style: share.map(|s| format!("--sw-d: {s};")),
                        "aria-label": label,
                        "aria-keyshortcuts": swipe.key(),
                        title: label,
                        disabled: SwipeRoute::of(swipe, card_on_top) == SwipeRoute::Ignore
                            || (swipe == Swipe::Down && !can_undo),
                        onclick: move |_| control.route(swipe, card_on_top, on_undo),
                        span { class: "web-swipe-arrow", DockIcon { path: swipe.arrow() } }
                        if labeled {
                            span { class: "web-swipe-dock-label", "{label}" }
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

    #[test]
    fn a_button_lights_in_its_actions_color() {
        assert_eq!(tone(Swipe::Right, "Add"), "success");
        assert_eq!(tone(Swipe::Right, "Remove"), "error");
        assert_eq!(tone(Swipe::Up, "Maybeboard"), "warning");
        assert_eq!(tone(Swipe::Left, "Skip"), "muted");
        assert_eq!(tone(Swipe::Down, "Undo"), "muted");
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
    fn only_the_leaned_button_lights_and_the_fired_one_flashes() {
        let html = arrows(
            Some(Lean {
                swipe: Swipe::Right,
                share: 0.6,
            }),
            None,
        );
        assert!(
            html.contains(
                "swipe-lit swipe-lit-strong\" data-tone=\"success\" style=\"--sw-d: 0.6;"
            )
        );
        assert_eq!(html.matches("swipe-lit").count(), 2);
        assert!(!html.contains("web-swipe-dock-label"));
        let html = arrows(None, Some((Swipe::Left, true)));
        assert!(html.contains("web-swipe-dock-btn swipe-fire-b\" data-tone=\"muted\""));
        assert!(!html.contains("swipe-lit") && !html.contains("--sw-d"));
    }
}
