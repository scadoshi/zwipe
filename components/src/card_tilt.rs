//! A card leaning toward the mouse over it: a deck page's stack card, a featured card in a deck
//! page's head, a lifted card in Home's hand, or a Foil effect example in Settings.
//!
//! A mouse over a card in a deck page's stacks, over a featured card's image in the page's head,
//! over a linked card in Home's hand, or over a Foil effect example in Settings, leans it toward
//! where the pointer is on it, from corner to corner, by at most 6 degrees each way (`MOST` in
//! [`TILT_JS`]): the lift's hover lean (`window.__zwipeMotion.lean`), which leans the lifted card 4
//! degrees. While it leans it rises a little and a soft shine sits under the pointer. The shine
//! lies flat on the card's box, so it fades out while a card inside turns (`turning`,
//! [`crate::turn_mark`]) and comes back after. Leaving the card eases it back. A touch, a pen, a
//! button held down, a dealing stack and `prefers-reduced-motion` lean nothing, and a tap stack (a
//! phone's) has no hover to lean on.
//!
//! The lean is measured against a box the card's own turn, float and rise never move: a stack
//! card's slot, a hand card's link, an example card's own place, or for a featured card the head card around it, at the
//! image's own layout size, since the image tops it above its chips. A hand card's face only
//! takes the pointer once its card is lifted, so a resting card and a loading card shape never
//! lean, and an example card leans once its image has loaded.

use dioxus::prelude::*;

/// The tilt, installed once per page. It writes the card's angles and the pointer's place on it
/// into `--tilt-rx`, `--tilt-ry`, `--tilt-px` and `--tilt-py`, and marks it `tilting`; magic.css
/// draws them.
const TILT_JS: &str = r"if (!window.__zwipeCardTilt) {
  window.__zwipeCardTilt = true;
  const M = window.__zwipeMotion, MOST = 6;
  const SEL = '__SEL__';
  const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
  const VARS = ['--tilt-rx', '--tilt-ry', '--tilt-px', '--tilt-py'];
  let on = null;
  const off = () => {
    if (!on) return;
    on.classList.remove('tilting');
    for (const v of VARS) on.style.removeProperty(v);
    on = null;
  };
  const frame = (c) => {
    const r = c.parentElement.getBoundingClientRect();
    return c.classList.contains('deck-head-card-image')
      ? { left: r.left, top: r.top, width: c.offsetWidth, height: c.offsetHeight }
      : r;
  };
  document.addEventListener('pointermove', (e) => {
    const c = e.pointerType === 'mouse' && !e.buttons && !still() && e.target instanceof Element
      ? e.target.closest(SEL)
      : null;
    if (c !== on) off();
    if (!c || !c.parentElement) return;
    on = c;
    const r = frame(c), { rx, ry } = M.lean(r, e.clientX, e.clientY, MOST);
    c.classList.add('tilting');
    c.style.setProperty('--tilt-rx', rx.toFixed(2) + 'deg');
    c.style.setProperty('--tilt-ry', ry.toFixed(2) + 'deg');
    c.style.setProperty('--tilt-px', ((e.clientX - r.left) / Math.max(1, r.width) * 100).toFixed(1) + '%');
    c.style.setProperty('--tilt-py', ((e.clientY - r.top) / Math.max(1, r.height) * 100).toFixed(1) + '%');
  }, { passive: true });
  // The pointer leaving the window leaves the card too.
  document.addEventListener('pointerout', (e) => { if (!e.relatedTarget) off(); }, { passive: true });
}";

/// What leans: a deck page's stack card, a featured card's image in its head and the face of a
/// linked card in Home's hand, and a loaded Foil effect example. The hand's loading shapes hold a
/// face outside any link, so they stay still.
const TILT_SELECTOR: &str = ".deck-stack .card-stack:not(.tap):not(.dealing) .card-stack-card, \
     .deck-head-card > .deck-head-card-image, .home-hand-link > .home-hand-face, \
     .foil-example-face.loaded";

/// Installs the card tilt on the page, with the shared motion it reads.
pub(crate) fn use_card_tilt() {
    crate::use_card_motion();
    crate::turn_mark::use_turn_mark();
    use_hook(|| {
        document::eval(&TILT_JS.replace("__SEL__", TILT_SELECTOR));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Home's hand leans the face of a card that links somewhere, and only that.
    #[test]
    fn the_hands_linked_faces_are_ones_the_tilt_selects() {
        let parts: Vec<&str> = TILT_SELECTOR.split(',').map(str::trim).collect();
        assert!(
            parts.contains(&".home-hand-link > .home-hand-face"),
            "{TILT_SELECTOR}"
        );
        assert!(!parts.contains(&".home-hand-face"), "{TILT_SELECTOR}");
        assert!(TILT_JS.contains("'__SEL__'"));
    }
}
