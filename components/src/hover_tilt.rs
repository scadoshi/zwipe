//! Hover tilt: with a mouse, a big card image leans a few degrees toward the pointer while it is
//! over the card, and eases back once it leaves. It is the showing card that tilts: the swipe
//! stack's top card, the card page's image (its wrapper marked [`HOVER_TILT_CLASS`]), the
//! Printings' card in the middle of the flow and each linked card in Home's hand, never a list
//! row's thumbnail, a loading card shape or the hand's first-deck card back. A touch, a press
//! (a drag or a click), or reduced motion never tilts it, and it takes no room, so nothing around
//! it moves. The lifted card leans the same way through its own spring ([`crate::CardLift`]).

use dioxus::prelude::*;

/// The class a host puts on a [`crate::FlippableCardImage`] to have its card tilt on hover.
pub const HOVER_TILT_CLASS: &str = "hover-tilt";

/// The tilt, installed once per page as `window.__zwipeTilt`.
///
/// Each mouse move over a card [`TILT_SELECTOR`] matches sets its `rotate` to lean the part
/// under the pointer toward the viewer, at most `MAX` degrees each way, from where the pointer
/// sits against the card's center and its untilted size, which a turn about its center keeps. Moving off the card, pressing a button,
/// leaving the window or a move from anything but a mouse clears it, and the sheet's transition
/// eases it back.
const TILT_JS: &str = r"if (!window.__zwipeTilt) {
  window.__zwipeTilt = true;
  const SEL = '__SEL__', MAX = 4;
  let on = null;
  const off = () => { if (on) { on.style.rotate = ''; on = null; } };
  const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
  document.addEventListener('pointermove', (e) => {
    const el = e.pointerType === 'mouse' && !e.buttons && !still() && e.target instanceof Element ? e.target.closest(SEL) : null;
    if (el !== on) off();
    if (!el || !el.offsetWidth || !el.offsetHeight) return;
    const r = el.getBoundingClientRect(), clamp = (v) => Math.max(-0.5, Math.min(0.5, v));
    const x = clamp((e.clientX - r.left - r.width / 2) / el.offsetWidth), y = clamp((e.clientY - r.top - r.height / 2) / el.offsetHeight);
    const rx = y * 2 * MAX, ry = -x * 2 * MAX, by = Math.hypot(rx, ry);
    on = el;
    el.style.rotate = by < 0.01 ? '' : rx.toFixed(3) + ' ' + ry.toFixed(3) + ' 0 ' + by.toFixed(2) + 'deg';
  }, { passive: true });
  document.addEventListener('pointerdown', off, true);
  document.documentElement.addEventListener('pointerleave', off);
}";

/// What tilts: a swipe stack's top card, a marked image's card, the Printings' middle card and
/// the face of each linked card in Home's hand. The hand's ghosts and its first-deck card back
/// hold a face outside any link, so they stay still.
const TILT_SELECTOR: &str = ".swipe-stack-card.top .flip-face, .hover-tilt > .flip-face, \
     .cover-flow-card.selected, .home-hand-link > .home-hand-face";

/// Installs the hover tilt (`TILT_JS`) on the page, once, for a host that shows a card that
/// tilts.
pub fn use_hover_tilt() {
    use_hook(|| {
        document::eval(&TILT_JS.replace("__SEL__", TILT_SELECTOR));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The class the selector names is the one hosts are given.
    #[test]
    fn the_marked_image_is_one_the_tilt_selects() {
        assert!(TILT_SELECTOR.contains(&format!(".{HOVER_TILT_CLASS} > .flip-face")));
    }

    /// Home's hand tilts the face of a card that links somewhere, and only that.
    #[test]
    fn the_hands_linked_faces_are_ones_the_tilt_selects() {
        assert!(TILT_SELECTOR.contains(".home-hand-link > .home-hand-face"));
        assert!(
            !TILT_SELECTOR
                .split(", ")
                .any(|part| part.trim() == ".home-hand-face"),
            "{TILT_SELECTOR}"
        );
    }

    /// Only a mouse with no button down tilts a card, and never under reduced motion.
    #[test]
    fn only_a_free_mouse_tilts() {
        assert!(TILT_JS.contains("e.pointerType === 'mouse' && !e.buttons && !still()"));
        assert!(TILT_JS.contains("MAX = 4"));
    }

    /// The tilt takes no room: it turns the card, never its box.
    #[test]
    fn the_tilt_is_a_rotate_only() {
        assert!(TILT_JS.contains("el.style.rotate ="));
        assert!(!TILT_JS.contains("style.transform"));
    }
}
