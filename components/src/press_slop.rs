//! A press on a card that may turn into a drag. Once the press travels past [`PRESS_SLOP_PX`] it
//! is a drag, and the click it ends on picks and opens nothing, so a short hesitant drag never
//! acts as a tap. The Printings cover flow (both styles) and a wide deck page's head cards use
//! it, and the Printings arrows skip a click that a drag on a card next to them ends in.

use dioxus::prelude::*;

/// How far a press moves, in px, before it is a drag: the dynamic focus engine's `SLOP`.
pub(crate) const PRESS_SLOP_PX: f64 = 6.0;

/// Whether a press from `from` that is now at `to` has gone past [`PRESS_SLOP_PX`] along either
/// axis.
fn past_slop(from: (f64, f64), to: (f64, f64)) -> bool {
    (to.0 - from.0).abs() > PRESS_SLOP_PX || (to.1 - from.1).abs() > PRESS_SLOP_PX
}

/// Where a press started and whether it has become a drag. `dragged` holds from the move past
/// the slop until the next press, so the click that follows the release still sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PressSlop {
    from: Signal<Option<(f64, f64)>>,
    dragged: Signal<bool>,
}

/// A press slop for one host.
pub(crate) fn use_press_slop() -> PressSlop {
    PressSlop {
        from: use_signal(|| None),
        dragged: use_signal(|| false),
    }
}

impl PressSlop {
    /// A press starts at `at`, a drag no longer.
    pub(crate) fn down(mut self, at: (f64, f64)) {
        self.from.set(Some(at));
        self.dragged.set(false);
    }

    /// The pointer moved to `at`; past the slop the press is a drag.
    pub(crate) fn moved(mut self, at: (f64, f64)) {
        let Some(from) = *self.from.peek() else {
            return;
        };
        if !*self.dragged.peek() && past_slop(from, at) {
            self.dragged.set(true);
        }
    }

    /// The press ended; `dragged` stays for the click that follows.
    pub(crate) fn up(mut self) {
        self.from.set(None);
    }

    /// Forgets the last press, drag or not, for a press or a key that starts elsewhere.
    pub(crate) fn clear(mut self) {
        self.from.set(None);
        self.dragged.set(false);
    }

    /// Whether the press went past the slop, so its click must pick nothing.
    pub(crate) fn dragged(self) -> bool {
        *self.dragged.peek()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wobble_inside_the_slop_is_still_a_click() {
        assert!(!past_slop((100.0, 100.0), (104.0, 97.0)));
        assert!(!past_slop((100.0, 100.0), (106.0, 106.0)));
    }

    #[test]
    fn past_the_slop_either_way_is_a_drag() {
        assert!(past_slop((100.0, 100.0), (107.0, 100.0)));
        assert!(past_slop((100.0, 100.0), (93.0, 100.0)));
        assert!(past_slop((100.0, 100.0), (100.0, 108.0)));
    }

    /// A drag stays a drag for the click after it, until a press or a key elsewhere clears it.
    #[test]
    fn a_drag_holds_until_cleared() {
        fn app() -> Element {
            let press = use_press_slop();
            let seen = use_hook(move || {
                press.down((100.0, 100.0));
                press.moved((104.0, 100.0));
                let wobble = press.dragged();
                press.moved((120.0, 100.0));
                press.up();
                let dragged = press.dragged();
                press.clear();
                (wobble, dragged, press.dragged())
            });
            rsx! { "{seen:?}" }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        assert_eq!(dioxus_ssr::render(&dom), "(false, true, false)");
    }

    #[test]
    fn the_slop_is_the_dynamic_engine_s() {
        assert!(
            crate::dynamic_focus::FOCUS_JS.contains(&format!("const SLOP = {PRESS_SLOP_PX}, "))
        );
    }
}
