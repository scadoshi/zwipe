//! A deck page stack card leaning toward the mouse over it. A prototype.
//!
//! A mouse over a card in a deck page's stacks leans it toward where the pointer is on it, from
//! corner to corner, by at most 6 degrees each way (`MOST` in [`TILT_JS`]): the lift's hover lean
//! (`window.__zwipeMotion.lean`), which leans the lifted card 4 degrees. While it leans it rises a little out of the stack and
//! a soft shine sits under the pointer. Leaving the card eases it back. A touch, a pen, a button
//! held down, a dealing stack and `prefers-reduced-motion` lean nothing, and a tap stack (a phone's)
//! has no hover to lean on.
//!
//! The lean is measured against the card's slot, not the card, so the card's own turn, float and
//! rise never move the box it is measured in.

use dioxus::prelude::*;

/// The tilt, installed once per page. It writes the card's angles and the pointer's place on it
/// into `--tilt-rx`, `--tilt-ry`, `--tilt-px` and `--tilt-py`, and marks it `tilting`; magic.css
/// draws them.
const TILT_JS: &str = r"if (!window.__zwipeStackTilt) {
  window.__zwipeStackTilt = true;
  const M = window.__zwipeMotion, MOST = 6;
  const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
  const VARS = ['--tilt-rx', '--tilt-ry', '--tilt-px', '--tilt-py'];
  let on = null;
  const off = () => {
    if (!on) return;
    on.classList.remove('tilting');
    for (const v of VARS) on.style.removeProperty(v);
    on = null;
  };
  document.addEventListener('pointermove', (e) => {
    const c = e.pointerType === 'mouse' && !e.buttons && !still() && e.target instanceof Element
      ? e.target.closest('.deck-stack .card-stack:not(.tap):not(.dealing) .card-stack-card')
      : null;
    if (c !== on) off();
    if (!c || !c.parentElement) return;
    on = c;
    const r = c.parentElement.getBoundingClientRect(), { rx, ry } = M.lean(r, e.clientX, e.clientY, MOST);
    c.classList.add('tilting');
    c.style.setProperty('--tilt-rx', rx.toFixed(2) + 'deg');
    c.style.setProperty('--tilt-ry', ry.toFixed(2) + 'deg');
    c.style.setProperty('--tilt-px', ((e.clientX - r.left) / Math.max(1, r.width) * 100).toFixed(1) + '%');
    c.style.setProperty('--tilt-py', ((e.clientY - r.top) / Math.max(1, r.height) * 100).toFixed(1) + '%');
  }, { passive: true });
  // The pointer leaving the window leaves the card too.
  document.addEventListener('pointerout', (e) => { if (!e.relatedTarget) off(); }, { passive: true });
}";

/// Installs the stack tilt on the page, with the shared motion it reads.
pub(crate) fn use_stack_tilt() {
    crate::use_card_motion();
    use_hook(|| {
        document::eval(TILT_JS);
    });
}
