//! Card lift: a card taken up off the screen to look at. It grows out of the Image button that
//! opened it, or off its swipe stack for a double tap on the top card, to the middle of the window,
//! large, over a dimmed screen. A drag carries it and turns it in 3D as far as it goes, its back
//! coming round, and letting go springs it home to face the viewer; a double-faced card dragged
//! far enough turns over and rests on its other face. At phone widths a sideways drag turns it
//! right over while it stays whole on the screen. Letting go mid-flick throws it on off the
//! screen and ends the view. A clear tap on the dimmed screen sets it back down into where it came
//! from.
//!
//! Rust only mounts it and says when it closes. The motion runs in [`LIFT_JS`], installed once
//! per page: a pointer move notes where the pointer is, and one animation frame writes the card's
//! place and turn into its CSS variables. Reduced motion lifts and sets it down at once, rests it
//! at once and closes on a flick with no flight; a drag still carries it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::{ImageSize, ScryfallData};
use zwipe_ui::card::finish::Finish;
use zwipe_ui::card::turn::{UPSIDE_CLASS, is_flip_layout, turn_faces, upside_rotate};
use zwipe_ui::shortcuts::{self, LiftKey};

use crate::icons::{DockIcon, FLIP};
use crate::meld::{MeldSource, MeldToggle};
use crate::{FlippableCardImage, MELD, data_action, use_meld, use_shown_finish};

/// How long the lift and the set-down run, in milliseconds. A host waits this long after a close
/// before it clears the card, so the set-down plays out.
pub const CARD_LIFT_MS: u64 = 400;

/// How far a press may move, in CSS pixels, and still count as a tap that sets the card down.
const TAP_SLOP: f64 = 10.0;

/// Scryfall's id for the standard Magic card back, for a printing that names none.
const STANDARD_BACK: &str = "0aeebaf5-8c7d-4636-9e82-8c27447861f7";

/// The large image of the card back `sd` is printed with, from Scryfall.
fn card_back_url(sd: &ScryfallData) -> String {
    let id = sd
        .card_back_id
        .map_or_else(|| STANDARD_BACK.to_owned(), |id| id.to_string());
    back_url(&id)
}

/// The large image of the card back with Scryfall's id `id`.
fn back_url(id: &str) -> String {
    let mut chars = id.chars();
    let (first, second) = (chars.next().unwrap_or('0'), chars.next().unwrap_or('0'));
    format!("https://backs.scryfall.io/large/{first}/{second}/{id}.jpg")
}

/// The lift's motion, installed once per page as `window.__zwipeLift`.
///
/// It notes the Image button, top swipe card or Home hand card last pressed, in the capture phase
/// ahead of every handler, and that element is the lift's source: the card grows out of its box (a swipe card's
/// art, not the card's larger box), scaled to the box's area, and `close` shrinks it back in. A
/// swipe card lifted with nothing pressed (by a key) comes off the top of its stack. A swipe card
/// comes forward off the stack and sets back onto it, hidden while its card is up; a button stays
/// as it is the whole time. `drop` shows a hidden swipe card again at once. A tap on the dim that
/// sets the card down swallows the press and the click a touch screen sends after it, so nothing
/// under the dim takes the tap. A press on the card captures the pointer: each move notes where the
/// pointer has carried the card and how far that turns it, and the next animation frame draws it,
/// so a frame draws once however many moves came in. A second finger's press does nothing until
/// the first lets go. The turn has no limit, so the back comes
/// round (a single-faced card's is the card back it was printed with). At phone widths a sideways
/// drag turns it sooner and moves it only within the room beside it. Letting go springs it home:
/// face on for a single-faced card, on the nearer face for a double-faced one. Letting go mid-flick
/// (fast, straight and still moving) throws the card on instead, from that frame at that speed and
/// turn, in an arc off the screen; the dim fades as it goes, and the host is told to close it. The lift and the set-down both ease out: the card moves at once and settles. It stays solid
/// through a set-down and fades only in its last stretch, as it reaches its box. A face whose
/// image is still loading as the card lifts grows as a pulsing ghost of the card, and the image
/// eases in over it once loaded and decoded; one that never loads keeps the ghost.
pub(crate) const LIFT_JS: &str = r"if (!window.__zwipeLift) {
  const L = window.__zwipeLift = { anchor: null, at: 0, src: null, end: null, watcher: null, w: 1, per: { x: 0, y: 0 }, hx: 0, hy: 0, rx: 0, ry: 0, x: 0, y: 0, tx: 0, ty: 0, v: { rx: 0, ry: 0, x: 0, y: 0 } };
  const MS = 400, TAP = 10, SWALLOW_MS = 700, EASE = 'cubic-bezier(0.22, 0.61, 0.36, 1)', FADE_MS = 400;
  // How far into a grow the card is fully shown, and into a set-down it starts to fade.
  const SHOW = 0.15, HIDE = 0.8;
  // A drag carries the card with the pointer and turns it, with no limit, by how far it goes
  // against the card's width, so its back comes round as soon on a phone as on a wide screen. It
  // starts at a quarter turn for each QUARTER_WIDTHS and quickens, so a short drag only tips it
  // while a drag of FLIP_WIDTHS turns it right over, about a phone's width; let go, it springs
  // home on STIFF and DAMP.
  const QUARTER_WIDTHS = 0.875, FLIP_WIDTHS = 1.125, STIFF = 120, DAMP = 14;
  // A mouse over the card, with no button down, leans it toward the pointer by at most HOVER
  // degrees each way.
  const HOVER = 4;
  // At phone widths the card nearly fills the window, so a sideways drag turns it over in
  // PHONE_SHARE of that way, and the card moves at most half the room beside it.
  const PHONE = '(max-width: 599px)', PHONE_SHARE = 0.4;
  const START = 90 / QUARTER_WIDTHS, QUICKEN = 180 / FLIP_WIDTHS / FLIP_WIDTHS - START / FLIP_WIDTHS;
  // The turn in degrees for a drag of d px, and its rate in degrees per px there.
  const turn = (d) => { const u = Math.abs(d) / L.w; return Math.sign(d) * (START * u + QUICKEN * u * u); };
  const rate = (d) => (START + 2 * QUICKEN * Math.abs(d) / L.w) / L.w;
  // A flick (window.__zwipeMotion's flickOf) flies on from where it was let go, at the speed and
  // turn it was let go with, for FLY_MS.
  const M = window.__zwipeMotion, FLY_MS = 420;
  const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
  const onScreen = (el) => { if (!el || !el.isConnected) return false; const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0 && r.bottom > 0 && r.top < innerHeight && r.right > 0 && r.left < innerWidth; };
  const card = () => document.querySelector('.card-lift .card-lift-card');
  const place = () => document.querySelector('.card-lift .card-lift-place');
  const mark = (e) => { const b = e.target instanceof Element ? e.target.closest('[data-action=image], .swipe-stack-card.top, .home-hand-link') : null; if (b) { L.anchor = b; L.at = performance.now(); } };
  document.addEventListener('pointerdown', mark, true);
  document.addEventListener('click', mark, true);
  // A key lifts with nothing pressed; a key that presses a button notes it again in its click.
  document.addEventListener('keydown', () => { L.anchor = null; }, true);
  // The box a lift grows out of and sets back into: a swipe card's art, inside the card's larger
  // box, else the source itself.
  const boxOf = (el) => {
    const art = el.matches('.swipe-stack-card') ? [...el.querySelectorAll('.flip-face img, .card-proxy-slot, img')].find(onScreen) : null;
    return (art || el).getBoundingClientRect();
  };
  // A tap on the dim, outside the card and its buttons: it sets the card down, and the click a
  // touch screen sends after it, aimed at whatever is under the dim, is swallowed.
  const onDim = (e) => e.target instanceof Element && e.target.closest('.card-lift') && !e.target.closest('.card-lift-card, button');
  let dimAt = null;
  L.swallow = 0;
  document.addEventListener('pointerdown', (e) => {
    L.swallow = 0;
    dimAt = null;
    // While a finger drags the card another one's press, on the card or on the dim, does nothing.
    if (drag && drag.id !== e.pointerId) { e.preventDefault(); e.stopPropagation(); return; }
    dimAt = onDim(e) ? [e.clientX, e.clientY] : null;
    if (dimAt) e.preventDefault();
  }, true);
  document.addEventListener('pointerup', (e) => {
    if (dimAt && onDim(e) && Math.hypot(e.clientX - dimAt[0], e.clientY - dimAt[1]) <= TAP) { e.preventDefault(); L.swallow = performance.now() + SWALLOW_MS; }
    dimAt = null;
  }, true);
  for (const type of ['mousedown', 'mouseup', 'click']) {
    window.addEventListener(type, (e) => {
      if (performance.now() < L.swallow && !(e.target instanceof Element && e.target.closest('.card-lift-card, .card-lift button'))) { e.preventDefault(); e.stopPropagation(); }
      if (type === 'click') L.swallow = 0;
    }, true);
  }
  // The screen behind a lift holds still: each scroller the lift sits in stops where it is, and
  // a touch or wheel that would scroll or bounce the page is cancelled, until no lift is left.
  // Each scroller gets back its own overflow and scroll position.
  const lifted = () => document.querySelector('.card-lift');
  let held = [];
  const free = () => {
    for (const [el, overflow, top, left] of held) { el.style.overflow = overflow; el.scrollTop = top; el.scrollLeft = left; }
    held = [];
  };
  const hold = (lift) => {
    free();
    for (let el = lift.parentElement; el; el = el.parentElement) {
      const s = getComputedStyle(el);
      if (el !== document.scrollingElement && !/auto|scroll/.test(s.overflowY + s.overflowX)) continue;
      held.push([el, el.style.overflow, el.scrollTop, el.scrollLeft]);
      el.style.overflow = 'hidden';
    }
  };
  for (const type of ['touchmove', 'wheel']) {
    document.addEventListener(type, (e) => {
      if (!held.length) return;
      if (!lifted()) free(); else if (e.cancelable) e.preventDefault();
    }, { capture: true, passive: false });
  }
  // Frees the screen once the lift has left the page, looking each frame for up to FREE_FRAMES,
  // since the script that asks can run before the lift leaves.
  const FREE_FRAMES = 60;
  L.free = (left = FREE_FRAMES) => requestAnimationFrame(() => {
    if (!lifted()) free(); else if (left > 0) L.free(left - 1);
  });
  // The card's place and turn as its variables: how far it has moved, its two angles, and the
  // sheen's offset, which follows the tilt of the face toward the viewer.
  const draw = () => {
    const c = card();
    if (!c) return;
    const facing = ((L.ry % 180) + 270) % 180 - 90;
    c.style.setProperty('--lift-x', L.x.toFixed(1) + 'px');
    c.style.setProperty('--lift-y', L.y.toFixed(1) + 'px');
    c.style.setProperty('--lift-rx', L.rx.toFixed(2) + 'deg');
    c.style.setProperty('--lift-ry', L.ry.toFixed(2) + 'deg');
    c.style.setProperty('--lift-sx', (facing - L.rx).toFixed(2));
  };
  let drag = null, raf = 0, last = 0;
  const tick = (t) => {
    raf = 0;
    if (drag) { Object.assign(L, drag.at); draw(); return; }
    const dt = last ? Math.min(0.032, (t - last) / 1000) : 1 / 60;
    last = t;
    let off = 0;
    for (const [k, to] of homes()) {
      L.v[k] += (-STIFF * (L[k] - to) - DAMP * L.v[k]) * dt;
      L[k] += L.v[k] * dt;
      off += Math.abs(L[k] - to) + Math.abs(L.v[k]);
    }
    if (off < 0.1) { settle(); last = 0; return; }
    draw();
    raf = requestAnimationFrame(tick);
  };
  // Where each of the card's axes comes to rest: back in its place, facing the viewer, leaned
  // toward a hovering mouse.
  const homes = () => [['rx', L.tx + L.hx], ['ry', L.ty + L.hy], ['x', 0], ['y', 0]];
  const settle = () => { for (const [k, to] of homes()) { L[k] = to; L.v[k] = 0; } draw(); };
  const kick = () => { if (!raf) raf = requestAnimationFrame(tick); };
  const rest = () => {
    if (still()) { settle(); return; }
    last = 0; kick();
  };
  document.addEventListener('pointerdown', (e) => {
    const c = card();
    if (!c || e.button !== 0 || !(e.target instanceof Element) || !c.contains(e.target) || e.target.closest('button')) return;
    if (L.flying || c.closest('.card-lift').classList.contains('dismissing')) return;
    e.preventDefault();
    c.setPointerCapture(e.pointerId);
    L.hx = 0; L.hy = 0;
    const at = { rx: L.rx, ry: L.ry, x: L.x, y: L.y };
    L.w = Math.max(1, place().offsetWidth);
    L.per = { x: rate(0), y: rate(0) };
    // How far a sideways drag may move the card at phone widths, in px; null moves it freely.
    const room = matchMedia(PHONE).matches ? Math.max(0, innerWidth - L.w) / 4 : null;
    drag = { id: e.pointerId, px: e.clientX, py: e.clientY, from: { ...at }, at, room, ty: L.ty, two: c.classList.contains('card-lift-two'), trail: [[e.timeStamp, e.clientX, e.clientY]] };
    L.v = { rx: 0, ry: 0, x: 0, y: 0 };
  });
  document.addEventListener('pointermove', (e) => {
    if (!drag || e.pointerId !== drag.id) return;
    const dx = e.clientX - drag.px, dy = e.clientY - drag.py, f = drag.from;
    const { room } = drag, wide = room === null;
    const x = wide ? f.x + dx : Math.max(-room, Math.min(room, f.x + dx * room / (FLIP_WIDTHS * PHONE_SHARE * L.w)));
    drag.at = { x, y: f.y + dy, rx: f.rx - turn(dy), ry: f.ry + turn(wide ? dx : dx / PHONE_SHARE) };
    L.per = { x: rate(dx), y: rate(dy) };
    M.note(drag, e);
    kick();
  });
  // A mouse over the card leans it toward the pointer from where it sits in the card's box, on
  // the spring; off the card, with a button down, flying or setting down, it leans back.
  document.addEventListener('pointermove', (e) => {
    if (drag || L.flying) return;
    const c = card(), p = place();
    const over = c && p && e.pointerType === 'mouse' && !e.buttons && !still() && e.target instanceof Element && c.contains(e.target) && !c.closest('.card-lift').classList.contains('dismissing');
    const { rx: hx, ry: hy } = over ? M.lean(p.getBoundingClientRect(), e.clientX, e.clientY, HOVER) : { rx: 0, ry: 0 };
    if (hx === L.hx && hy === L.hy) return;
    L.hx = hx; L.hy = hy;
    rest();
  }, { passive: true });
  // Keeps the pointer's last moments, for the speed it lets go at.
  // Throws the card on from where it was let go, at the speed it was moving and turning, so the
  // flight picks up the drag's last frame: it keeps turning at the rate the drag last turned for
  // each px it travels (at phone widths, the rate of a wide screen's drag), so its back comes
  // round, and arcs down under gravity. A push along the throw, growing from nothing, carries it
  // out through the edge it was thrown at by the end, as a throw up that gravity would bring
  // back. The first frame is drawn at once, in the release. The dim fades over the flight, and
  // the host is told to close it so that its clear, CARD_LIFT_MS after, lands as the flight
  // ends; the view ends as a tap on the dim ends it.
  let stopFly = null;
  const fly = (f) => {
    const p = place(), c = card(), lift = p && p.closest('.card-lift');
    if (!p || !c || !L.onClose || lift.classList.contains('dismissing')) return false;
    const tell = L.onClose;
    L.flying = true;
    // The swipe card it came off shows again at once, so the stack under the flight is unchanged.
    L.drop();
    if (still()) { tell(); return true; }
    const base = getComputedStyle(p).transform, growing = base !== 'none' && p.getAnimations().length > 0;
    if (L.end) L.end();
    if (growing) p.style.transform = base;
    const T = FLY_MS / 1000;
    const bd = lift.previousElementSibling;
    if (bd && bd.matches('.card-lift-backdrop')) { bd.style.transition = 'opacity ' + FLY_MS + 'ms ease-out'; bd.style.opacity = '0'; }
    setTimeout(tell, Math.max(0, FLY_MS - MS));
    const r = p.getBoundingClientRect();
    const box = { cx: r.left + r.width / 2, cy: r.top + r.height / 2, half: Math.hypot(r.width, r.height) / 2 + 8 };
    const from = { x: L.x, y: L.y, rx: L.rx, ry: L.ry }, at = M.throwPath(box, from, f, T);
    stopFly = M.run(T, (s) => {
      [L.x, L.y] = at(s);
      L.rx = from.rx - (L.y - from.y) * L.per.y;
      L.ry = from.ry + (L.x - from.x) * L.per.x;
      draw();
    }, () => { stopFly = null; p.style.visibility = 'hidden'; });
    return true;
  };
  const release = (e) => {
    if (!drag || e.pointerId !== drag.id) return;
    Object.assign(L, drag.at);
    const two = drag.two, from = drag.ty, f = e.type === 'pointerup' ? M.flickOf(drag, e) : null;
    drag = null;
    if (f && fly(f)) return;
    L.tx = Math.round(L.rx / 360) * 360; L.ty = Math.round(L.ry / (two ? 180 : 360)) * (two ? 180 : 360);
    // A two-sided card dragged over onto its other side tells the host, as its Flip does.
    if (two && L.onTurn && Math.round((L.ty - from) / 180) % 2 !== 0) L.onTurn();
    rest();
  };
  document.addEventListener('pointerup', release);
  document.addEventListener('pointercancel', release);
  L.flip = () => { L.tx = 0; L.ty = (Math.round(L.ry / 180) + 1) * 180; rest(); };
  // Grows the card out of `from` (`open`) or shrinks it back in (`close`). With no `from` it
  // rises into place, or sinks away. `start`, when given, is where a set-down begins: the frame a
  // grow still running had reached, so a close mid-grow turns back from there instead of jumping
  // to full size first. The transform eases out; the opacity runs on its own clock, so the card
  // shows in the first 15% of a grow and stays solid until the last 20% of a set-down, when it
  // is nearly in its box.
  const morph = (p, from, way, start) => {
    const opening = way === 'open', to = p.getBoundingClientRect();
    let small;
    if (from) {
      const s = Math.sqrt((from.width * from.height) / (to.width * to.height));
      const x = from.left + from.width / 2 - (to.left + to.width / 2), y = from.top + from.height / 2 - (to.top + to.height / 2);
      small = 'translate(' + x + 'px, ' + y + 'px) scale(' + s + ')';
    } else {
      small = 'translateY(24px) scale(0.96)';
    }
    const fades = !(from && L.src && L.src.matches('.swipe-stack-card'));
    const shown = start ? Number(start.opacity) : 1;
    const timing = { duration: MS, fill: 'forwards' };
    const moves = [p.animate(opening ? [{ transform: small }, { transform: 'none' }] : [{ transform: start ? start.transform : 'none' }, { transform: small }], { ...timing, easing: EASE })];
    if (fades) moves.push(p.animate(opening ? [{ opacity: 0 }, { opacity: 1, offset: SHOW }, { opacity: 1 }] : [{ opacity: shown }, { opacity: shown, offset: HIDE }, { opacity: 0 }], timing));
    let done = false;
    const end = () => {
      if (done) return; done = true;
      if (opening) for (const a of moves) a.cancel(); else L.drop();
      if (L.end === end) L.end = null;
    };
    L.end = end;
    Promise.all(moves.map((a) => a.finished)).then(end, () => {});
  };
  // A face whose image has not loaded shows a ghost of the card that pulses until it has; the
  // image then eases in over the ghost, which goes once it is covered. A failed image keeps it.
  const watch = (c) => {
    for (const img of c.querySelectorAll('.card-lift-face > img')) {
      if (img.complete && img.naturalWidth > 0) continue;
      const face = img.parentElement;
      face.dataset.liftLoading = '1';
      img.addEventListener('load', () => {
        img.decode().catch(() => {}).then(() => {
          if (!img.naturalWidth || !face.isConnected) return;
          face.dataset.liftLoading = 'in';
          setTimeout(() => { if (face.dataset.liftLoading === 'in') delete face.dataset.liftLoading; }, still() ? 0 : FADE_MS);
        });
      }, { once: true });
    }
  };
  L.open = () => {
    const p = place(), c = card();
    if (!p || !c) return;
    if (L.end) L.end();
    L.drop();
    drag = null;
    if (stopFly) stopFly();
    stopFly = null; L.flying = false;
    p.style.transform = ''; p.style.visibility = ''; c.style.transform = '';
    const bd = p.closest('.card-lift').previousElementSibling;
    if (bd) { bd.style.transition = ''; bd.style.opacity = ''; }
    L.rx = 0; L.ry = c.dataset.liftFace === '1' ? 180 : 0;
    L.x = 0; L.y = 0; L.tx = L.rx; L.ty = L.ry; L.hx = 0; L.hy = 0; L.v = { rx: 0, ry: 0, x: 0, y: 0 };
    draw();
    watch(c);
    const pressed = L.anchor && performance.now() - L.at < 2000 && onScreen(L.anchor) ? L.anchor : null;
    L.src = pressed || (p.closest('.card-lift-full') ? document.querySelector('.swipe-stack-card.top') : null);
    // The set-down starts as the host's `dismissing` class lands, in the task that applies it, so
    // the card leaves in the frame the dim starts to fade instead of waiting a frame or more for
    // the host's close script.
    const lift = p.closest('.card-lift');
    hold(lift);
    if (L.watcher) L.watcher.disconnect();
    L.watcher = new MutationObserver(() => { if (lift.classList.contains('dismissing')) L.close(); });
    L.watcher.observe(lift, { attributes: true, attributeFilter: ['class'] });
    if (still()) return;
    if (L.src && L.src.matches('.swipe-stack-card')) L.src.classList.add('card-lift-source');
    morph(p, L.src ? boxOf(L.src) : null, 'open');
  };
  L.close = () => {
    const p = place();
    if (!p || p.dataset.closing) return;
    p.dataset.closing = '1';
    if (L.watcher) { L.watcher.disconnect(); L.watcher = null; }
    const growing = p.getAnimations().length > 0, now = getComputedStyle(p);
    const start = growing ? { transform: now.transform, opacity: now.opacity } : null;
    if (L.flying) return;
    if (L.end) L.end();
    drag = null;
    const shown = L.src && onScreen(L.src);
    if (still()) { L.drop(); return; }
    L.tx = 0; L.ty = Math.round(L.ry / 180) * 180; L.hx = 0; L.hy = 0; rest();
    morph(p, shown ? boxOf(L.src) : null, 'close', start);
  };
  L.drop = () => { if (L.src) L.src.classList.remove('card-lift-source'); L.src = null; };
}";

/// The keys while a lift is open, installed once per page as `window.__zwipeLiftKeys`. The lift
/// covers the page, so it keeps every key from the screen behind: it listens on the window in the
/// capture phase, ahead of every other listener. It answers [`shortcuts::lift_key`]'s itself, I
/// setting the card down, as Esc does, and V pressing the lift's own Flip, else its Meld. Esc and
/// Tab go on to the host, which closes the top layer and keeps Tab in the lift, and Enter and Space
/// go on to a control of the lift that has focus. Any other key stops here and presses or scrolls
/// nothing; a combo keeps the browser's own action. A key while typing, or while the lift sets down
/// or flies off, passes on.
fn lift_keys_js() -> String {
    let actions = shortcuts::LIFT_KEYS
        .iter()
        .filter_map(|key| {
            let action = match shortcuts::lift_key(key)? {
                LiftKey::SetDown => "down",
                LiftKey::Flip => "flip",
            };
            Some(format!("{key:?}: '{action}'"))
        })
        .collect::<Vec<_>>()
        .join(", ");
    let flip = data_action::FLIP_OR_MELD
        .iter()
        .map(|action| format!(".card-lift [data-action={action}]"))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "if (!window.__zwipeLiftKeys) {{
  window.__zwipeLiftKeys = true;
  const ACTIONS = {{ {actions} }};
  window.addEventListener('keydown', (e) => {{
    const L = window.__zwipeLift, lift = document.querySelector('.card-lift'), at = e.target instanceof Element ? e.target : null;
    if (!L || !lift || lift.classList.contains('dismissing') || L.flying) return;
    if (at && at.closest('input, textarea, [contenteditable]')) return;
    const press = e.key === 'Enter' || e.key === ' ';
    if (e.key === 'Escape' || e.key === 'Tab' || (press && at && at.closest('.card-lift'))) return;
    if (e.ctrlKey || e.metaKey || e.altKey || (!press && e.key.length !== 1)) {{ e.stopImmediatePropagation(); return; }}
    e.preventDefault(); e.stopImmediatePropagation();
    const act = ACTIONS[e.key];
    if (act === 'down') {{ if (L.onClose) L.onClose(); }} else if (act) document.querySelector('{flip}')?.click();
  }}, true);
}}"
    )
}

/// Lifts the card that just mounted, and sends `true` each time it is flicked away or I sets it
/// down, `false` each time a drag turns it over onto its other side. See [`LIFT_JS`].
const OPEN_JS: &str = "if (window.__zwipeLift) { window.__zwipeLift.onClose = () => dioxus.send(true); window.__zwipeLift.onTurn = () => dioxus.send(false); window.__zwipeLift.open(); }";

/// Sets the lifted card down. See [`LIFT_JS`].
const CLOSE_JS: &str = "window.__zwipeLift && window.__zwipeLift.close();";

/// Shows the card image the lift came out of again, at once, as the lift unmounts, and lets the
/// screen behind scroll again.
const DROP_JS: &str =
    "if (window.__zwipeLift) { window.__zwipeLift.drop(); window.__zwipeLift.free(); }";

/// Turns a double-faced card over to its other face.
const FLIP_JS: &str = "window.__zwipeLift && window.__zwipeLift.flip();";

/// Installs the lift's motion (`LIFT_JS`) on the page. A host that can open a [`CardLift`]
/// calls it where it is always mounted, so the Image button pressed first is already noted and the
/// first lift grows out of its card.
pub fn use_card_lift() {
    crate::use_card_motion();
    use_hook(|| {
        document::eval(LIFT_JS);
        document::eval(&lift_keys_js());
    });
}

/// What a host lifts: the card and the face it opens on.
type Lifted = Signal<Option<(ScryfallData, usize)>>;

/// A host's lift as it sets down, from [`use_lift_reopen`]: a card the host opened again while the
/// last one was still setting down opens afresh once the set-down ends, instead of being cleared
/// with it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LiftReopen {
    card: Lifted,
    dismissing: Signal<bool>,
    noted: Signal<bool>,
}

impl LiftReopen {
    /// Ends the set-down, `CARD_LIFT_MS` after it began: clears the card, then, a frame later so
    /// the lift unmounts first, opens the one the host asked for meanwhile.
    pub async fn end(mut self) {
        let again = std::mem::take(&mut *self.noted.write()).then(|| self.card.peek().clone());
        self.card.set(None);
        self.dismissing.set(false);
        if let Some(Some(card)) = again {
            let _ = document::eval(FRAME_JS).recv::<bool>().await;
            self.card.set(Some(card));
        }
    }
}

/// Answers on the next animation frame.
const FRAME_JS: &str = "requestAnimationFrame(() => dioxus.send(true));";

/// Notes each card the host puts in `card` while `dismissing` holds, for [`LiftReopen::end`].
pub fn use_lift_reopen(card: Lifted, dismissing: Signal<bool>) -> LiftReopen {
    let mut noted = use_signal(|| false);
    use_effect(move || {
        if card.read().is_some() && *dismissing.peek() {
            noted.set(true);
        }
    });
    LiftReopen {
        card,
        dismissing,
        noted,
    }
}

/// The card `sd` lifted over a dimmed screen, opened on face `face` (0 = front): a printed card,
/// matte with an edge shadow, with a light sheen only when `finish` shines: the copy's own finish
/// where the host has one, else the printing's ([`Finish::of`]). A drag carries and turns it, a
/// double-faced card turns over when dragged far enough or by its Flip button, and a flick that
/// throws it off the screen, a clear tap on the dimmed screen or I calls `on_close`. The host keeps
/// it mounted with `closing` set for [`CARD_LIFT_MS`] after that, while it sets down. `style` goes
/// on both
/// layers, for the host's overlay stacking. The layers keep the last `style` the host gave while
/// open for as long as the lift stays mounted, since a host's overlay place goes as the card sets
/// down (on Back, a render before `closing` arrives) and the card would otherwise set down under
/// the sheet it was lifted from. `full` draws it to fill most of the screen, as a
/// swipe card comes forward off its stack. The layer keeps the `image-preview-container` class,
/// which the keyboard guards and the flip key look for. `above` and `below` stand centered over
/// and under the card's place and stay there while the card is dragged, with the card drawn
/// smaller to leave them room; a press on `below` never sets the card down, so it can hold a
/// button, and with it a double-faced card's Flip moves to the place's right end. A flip card
/// (layout "flip") has one image, which its Flip turns upside down in place and back. Each Flip
/// press reports the face it turned to through `on_face_change`, so the host's other places the
/// card shows turn with it.
#[component]
pub fn CardLift(
    sd: ScryfallData,
    #[props(default)] face: usize,
    closing: bool,
    #[props(default)] style: Option<String>,
    #[props(default)] full: bool,
    #[props(default)] finish: Option<Finish>,
    #[props(default)] above: Option<Element>,
    #[props(default)] below: Option<Element>,
    #[props(default)] on_face_change: Option<EventHandler<usize>>,
    on_close: EventHandler<()>,
) -> Element {
    use_card_lift();
    use_drop(|| {
        document::eval(DROP_JS);
    });
    use_effect(use_reactive!(|closing| {
        if closing {
            document::eval(CLOSE_JS);
        }
    }));
    let mut pressed: Signal<Option<(f64, f64)>> = use_signal(|| None);
    let placed_style: Rc<RefCell<Option<String>>> = use_hook(|| Rc::new(RefCell::new(None)));
    let style = match style {
        Some(style) if !closing => {
            placed_style.replace(Some(style.clone()));
            Some(style)
        }
        style => placed_style.borrow().clone().or(style),
    };

    let finish = use_shown_finish(&sd, finish);
    let shines = finish != Finish::Matte;
    let two = sd.face_count() > 1;
    let flip_card = is_flip_layout(&sd);
    let face_total = turn_faces(&sd);
    // The face its Flip presses, and drags that turn it over, have turned it to, which the host
    // hears of.
    let mut pressed_face = use_signal(|| face.min(face_total.saturating_sub(1)));
    // A flip card's face turns in place, the whole face with its box, a clockwise half turn a Flip.
    let spin = upside_rotate(("lift", sd.id), &sd, pressed_face());
    let mut press_flip = move || {
        let next = pressed_face
            .peek()
            .saturating_add(1)
            .checked_rem(face_total)
            .unwrap_or(0);
        pressed_face.set(next);
        if let Some(on_face_change) = on_face_change {
            on_face_change.call(next);
        }
    };
    let name_of = |index: usize| {
        sd.card_faces
            .as_ref()
            .and_then(|faces| faces.get(index))
            .map_or_else(|| sd.name.clone(), |face| face.name.clone())
    };
    let front = sd
        .face_image_url(0, ImageSize::Large)
        .map(|url| (url.to_owned(), name_of(0)));
    // A double-faced card's back: its image, or its text where it has none.
    let back = two.then(|| {
        sd.face_image_url(1, ImageSize::Large)
            .map(|url| (url.to_owned(), name_of(1)))
    });
    // A meld half turns to its melded card, which takes the place of the card back: Meld spins the
    // card the way Flip does, onto the melded card and on round to the half again.
    let meld = use_meld(&sd);
    let melded_seen: Rc<RefCell<Option<ScryfallData>>> = use_hook(|| Rc::new(RefCell::new(None)));
    if let Some(melded) = meld.shown() {
        melded_seen.replace(Some(melded.clone()));
    }
    let melded = melded_seen.borrow().clone();
    let melded_on = meld.shown().is_some();
    let meld_shown = use_hook(|| Rc::new(Cell::new(melded_on)));
    let turned_meld = Rc::clone(&meld_shown);
    use_effect(use_reactive!(|melded_on| {
        if meld_shown.replace(melded_on) != melded_on {
            document::eval(FLIP_JS);
        }
    }));
    let melded_back = melded.as_ref().and_then(|melded| {
        melded
            .face_image_url(0, ImageSize::Large)
            .map(|url| (url.to_owned(), melded.name.clone()))
    });
    let turnable = two || melded_back.is_some();
    // A drag that turns the card over onto its other side counts as its Flip or Meld: the host
    // hears of the face, and a meld half melds or unmelds wherever it shows, already turned.
    let melds = try_use_context::<MeldSource>();
    let dragged_sd = sd.clone();
    let dragged = use_callback(move |()| {
        if two {
            press_flip();
            return;
        }
        let toggle = MeldToggle::of(&dragged_sd, melds);
        if toggle.available() {
            turned_meld.set(!toggle.on());
            toggle.toggle();
        }
    });
    let shown_face = if two {
        face.min(1)
    } else {
        usize::from(melded_on)
    };
    let card_back = (!turnable).then(|| card_back_url(&sd));
    let card_class = if turnable {
        "card-lift-card card-lift-two"
    } else {
        "card-lift-card"
    };

    // Alone under the card they center there; beside a host's button they sit in its row.
    let alone = if below.is_some() {
        ""
    } else {
        " card-lift-flip"
    };
    let turn_buttons = rsx! {
        if two || flip_card {
            button {
                r#type: "button",
                class: "card-flip-button{alone}",
                "aria-label": "Flip",
                title: "Flip",
                "data-action": data_action::FLIP,
                onpointerdown: move |e| e.stop_propagation(),
                onpointerup: move |e| e.stop_propagation(),
                onclick: move |e| {
                    e.stop_propagation();
                    press_flip();
                    if two {
                        document::eval(FLIP_JS);
                    }
                },
                DockIcon { path: FLIP }
            }
        }
        if meld.available() {
            button {
                r#type: "button",
                class: "card-flip-button{alone} card-meld-button",
                "aria-label": "Meld",
                title: "Meld",
                "data-action": data_action::MELD,
                onpointerdown: move |e| e.stop_propagation(),
                onpointerup: move |e| e.stop_propagation(),
                onclick: move |e| {
                    e.stop_propagation();
                    meld.toggle();
                },
                DockIcon { path: MELD }
            }
        }
    };

    rsx! {
        div {
            class: if closing { "sheet-backdrop show card-lift-backdrop closing" } else { "sheet-backdrop show card-lift-backdrop" },
            style: style.clone(),
        }
        div {
            class: format!(
                "image-preview-container show card-lift{}{}",
                if closing { " dismissing" } else { "" },
                if full { " card-lift-full" } else { "" },
            ),
            style,
            onpointerdown: move |e| {
                let at = e.client_coordinates();
                pressed.set(Some((at.x, at.y)));
            },
            // A press and a release, not a click, so a tap right after another still counts on a
            // touch screen, where the browser can fold two quick taps into one click.
            onpointerup: move |e| {
                let at = e.client_coordinates();
                let tap = pressed().is_some_and(|(x, y)| (at.x - x).hypot(at.y - y) <= TAP_SLOP);
                pressed.set(None);
                if tap && !closing {
                    on_close.call(());
                }
            },
            div {
                class: "card-lift-place",
                onmounted: move |_| {
                    spawn(async move {
                        let mut flicks = document::eval(OPEN_JS);
                        while let Ok(closed) = flicks.recv::<bool>().await {
                            if closed {
                                on_close.call(());
                            } else {
                                dragged.call(());
                            }
                        }
                    });
                },
                div {
                    class: card_class,
                    "data-finish": finish.name(),
                    "data-lift-face": "{shown_face}",
                    onpointerdown: move |e| e.stop_propagation(),
                    onpointerup: move |e| e.stop_propagation(),
                    div {
                        class: if spin.is_some() { "card-lift-face card-lift-front two-sided-face {UPSIDE_CLASS}" } else { "card-lift-face card-lift-front two-sided-face" },
                        style: spin,
                        match front {
                            Some((url, alt)) => rsx! {
                                img { src: "{url}", alt: "{alt}", draggable: false }
                            },
                            None => rsx! {
                                FlippableCardImage {
                                    sd: sd.clone(),
                                    size: ImageSize::Large,
                                    class: "card-lift-proxy".to_string(),
                                    flippable: false,
                                    draggable: false,
                                }
                            },
                        }
                        if shines {
                            div { class: "card-lift-shine" }
                        }
                    }
                    if let Some(back) = back {
                        div { class: "card-lift-face card-lift-back two-sided-face two-sided-back",
                            match back {
                                Some((url, alt)) => rsx! {
                                    img { src: "{url}", alt: "{alt}", draggable: false }
                                },
                                None => rsx! {
                                    FlippableCardImage {
                                        sd: sd.clone(),
                                        size: ImageSize::Large,
                                        class: "card-lift-proxy".to_string(),
                                        flippable: false,
                                        draggable: false,
                                        initial_face: 1,
                                    }
                                },
                            }
                            if shines {
                                div { class: "card-lift-shine" }
                            }
                        }
                    }
                    // A meld half's back is its melded card.
                    if let Some((url, alt)) = melded_back.filter(|_| !two) {
                        div { class: "card-lift-face card-lift-back two-sided-face two-sided-back",
                            img { src: "{url}", alt: "{alt}", draggable: false }
                            if shines {
                                div { class: "card-lift-shine" }
                            }
                        }
                    }
                    // A single-faced card's back, seen as a drag or a flick turns it over.
                    if let Some(url) = card_back {
                        div { class: "card-lift-face card-lift-back two-sided-face two-sided-back",
                            img { src: "{url}", alt: "Card back", draggable: false }
                        }
                    }
                }
                if let Some(above) = above {
                    div { class: "card-lift-above", {above} }
                }
                match below {
                    // Under a host's button, Flip and Meld join it on one row, as under a held
                    // hand card.
                    Some(below) => rsx! {
                        div {
                            class: "card-lift-below card-go-row",
                            onpointerdown: move |e| e.stop_propagation(),
                            onpointerup: move |e| e.stop_propagation(),
                            {below}
                            {turn_buttons}
                        }
                    },
                    None => turn_buttons,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_and_the_host_wait_the_same_time() {
        assert!(LIFT_JS.contains(&format!("const MS = {CARD_LIFT_MS},")));
    }

    /// The number the script gives `name`.
    fn script_number(name: &str) -> f64 {
        LIFT_JS
            .split(&format!("{name} = "))
            .nth(1)
            .and_then(|rest| rest.split([',', ';']).next())
            .and_then(|n| n.parse().ok())
            .expect("the script names it")
    }

    /// The flight stays under half a second, and the host is told to close it so its clear lands as
    /// the flight ends.
    #[test]
    fn a_flicked_card_is_gone_as_the_host_clears_it() {
        let flight = script_number("FLY_MS");
        assert!(flight < 500.0, "{flight}");
        assert!(LIFT_JS.contains("setTimeout(tell, Math.max(0, FLY_MS - MS));"));
    }

    #[test]
    fn a_single_faced_card_falls_back_to_the_standard_card_back() {
        let card: zwipe_core::domain::card::Card =
            serde_json::from_str(include_str!("../../zwipe-ui/src/test_support/card.json"))
                .expect("the fixture parses");
        let mut sd = card.scryfall_data;
        sd.card_back_id = None;
        assert_eq!(
            card_back_url(&sd),
            "https://backs.scryfall.io/large/0/a/0aeebaf5-8c7d-4636-9e82-8c27447861f7.jpg"
        );
    }

    /// A drag turns the card by how far it carries it against the card's width, with no limit,
    /// gently at first and right over within `FLIP_WIDTHS`, and a flick's first frame is drawn in
    /// the release, from where the drag left it, never before it.
    #[test]
    fn a_drag_turns_the_card_freely_and_a_flick_picks_up_its_last_frame() {
        assert!(
            LIFT_JS.contains("rx: f.rx - turn(dy), ry: f.ry + turn(wide ? dx : dx / PHONE_SHARE)")
        );
        assert!(LIFT_JS.contains("QUARTER_WIDTHS = 0.875, FLIP_WIDTHS = 1.125"));
        assert!(LIFT_JS.contains("L.w = Math.max(1, place().offsetWidth);"));
        assert!(
            crate::card_motion::MOTION_JS.contains("Math.max(0, Math.min(T, (t - t0) / 1000))")
        );
        assert!(crate::card_motion::MOTION_JS.contains("tick(t0);"));
    }

    /// At the widths where the sheet sizes the card for a phone, a sideways drag turns it right
    /// over in 0.4 of a wide screen's way, and moves it at most half the room beside it.
    #[test]
    fn a_sideways_drag_on_a_phone_turns_the_card_within_the_room_beside_it() {
        let phone = "(max-width: 599px)";
        assert!(LIFT_JS.contains(&format!("PHONE = '{phone}', PHONE_SHARE = 0.4;")));
        assert!(
            LIFT_JS
                .contains("matchMedia(PHONE).matches ? Math.max(0, innerWidth - L.w) / 4 : null")
        );
        assert!(LIFT_JS.contains("Math.max(-room, Math.min(room, "));
        let sized = include_str!("../assets/card_lift.css")
            .split_once(&format!("@media {phone} {{"))
            .and_then(|(_, rest)| rest.split_once("\n}"));
        assert!(
            sized.is_some_and(|(body, _)| body.contains(".card-lift-place {")),
            "{phone} sizes the card for a phone"
        );
    }

    /// A second finger's press is dropped in the capture phase, ahead of the drag's own listener
    /// and the host's, so it neither restarts the first finger's drag nor sets the card down.
    #[test]
    fn a_second_finger_leaves_the_drag_alone() {
        let guard = "if (drag && drag.id !== e.pointerId) { e.preventDefault(); e.stopPropagation(); return; }";
        let at = LIFT_JS.find(guard).unwrap_or(usize::MAX);
        assert!(
            LIFT_JS.find("dimAt = onDim(e)").is_some_and(|tap| at < tap),
            "before a press on the dim counts as a tap"
        );
        assert!(
            LIFT_JS
                .find("c.setPointerCapture(e.pointerId)")
                .is_some_and(|start| at < start),
            "before a press starts a drag"
        );
    }

    /// A free mouse over the lifted card leans its resting angles a few degrees toward the
    /// pointer, and a press drops the lean before the drag takes the card.
    #[test]
    fn a_hovering_mouse_leans_the_lifted_card() {
        assert!(LIFT_JS.contains("const HOVER = 4;"));
        assert!(LIFT_JS.contains("[['rx', L.tx + L.hx], ['ry', L.ty + L.hy]"));
        assert!(LIFT_JS.contains("e.pointerType === 'mouse' && !e.buttons && !still()"));
        assert!(LIFT_JS.contains("L.hx = 0; L.hy = 0;\n    const at = "));
    }

    #[test]
    fn a_flick_closes_the_view_through_the_host() {
        assert!(OPEN_JS.contains("onClose = () => dioxus.send(true)"));
        assert!(LIFT_JS.contains("const tell = L.onClose;"));
    }

    /// An open lift answers every lift key the way zwipe-ui routes it, I setting it down through
    /// the host and V pressing its own Flip or Meld, and stops the key so the screen behind never
    /// hears it (a swipe screen's V would turn the card under the lift).
    #[test]
    fn the_lift_takes_its_keys_from_the_screen_behind() {
        let js = lift_keys_js();
        for key in shortcuts::LIFT_KEYS {
            let action = match shortcuts::lift_key(key) {
                Some(LiftKey::SetDown) => "down",
                Some(LiftKey::Flip) => "flip",
                None => panic!("{key} is a lift key"),
            };
            assert!(
                js.contains(&format!("\"{key}\": '{action}'")),
                "{key}: {js}"
            );
        }
        assert!(js.contains("e.preventDefault(); e.stopImmediatePropagation();"));
        assert!(js.contains("L.onClose()"));
        assert!(js.contains(".card-lift [data-action=flip], .card-lift [data-action=meld]"));
        assert!(js.contains("}, true);"), "in the capture phase: {js}");
    }

    /// A lift covers the page, so a key it doesn't answer (Q for Quick add, F for Filter, Ctrl+Z)
    /// stops at it; Esc, Tab and a press on the lift's own controls go on.
    #[test]
    fn a_lift_keeps_every_other_key_from_the_page_behind() {
        let js = lift_keys_js();
        let at = |part: &str| js.find(part).unwrap_or_else(|| panic!("{part}: {js}"));
        assert!(js.contains("window.addEventListener('keydown'"), "{js}");
        let passes = at(
            "if (e.key === 'Escape' || e.key === 'Tab' || (press && at && at.closest('.card-lift'))) return;",
        );
        let combo = at(
            "if (e.ctrlKey || e.metaKey || e.altKey || (!press && e.key.length !== 1)) { e.stopImmediatePropagation(); return; }",
        );
        let rest = at("e.preventDefault(); e.stopImmediatePropagation();");
        let acts = at("const act = ACTIONS[e.key];");
        assert!(
            passes < combo && combo < rest && rest < acts,
            "a key stops here whether or not the lift answers it: {js}"
        );
    }

    /// A lift holds the scrollers it sits in from the moment it opens, cancels the touches and
    /// wheels that would scroll the page, and frees them as it unmounts.
    #[test]
    fn the_screen_behind_a_lift_holds_still_until_it_unmounts() {
        assert!(LIFT_JS.contains("hold(lift);"));
        assert!(LIFT_JS.contains("{ capture: true, passive: false }"));
        assert!(DROP_JS.contains("window.__zwipeLift.free();"));
    }

    /// The class the layer takes as it sets down is the one the script watches to start the
    /// set-down, so the card leaves in the frame the class lands.
    #[test]
    fn the_script_sets_the_card_down_as_the_layer_turns_dismissing() {
        assert!(LIFT_JS.contains("lift.classList.contains('dismissing')) L.close();"));
    }

    /// A host whose overlay place goes when `placed` clears, as a host's back-stack place goes
    /// when its overlay closes: on a tap, in the same render that starts the set-down; on Back,
    /// one render before it.
    #[derive(Clone, Copy)]
    struct Host {
        closing: Signal<bool>,
        placed: Signal<bool>,
    }

    thread_local! {
        static HOST: std::cell::Cell<Option<Host>> = const { std::cell::Cell::new(None) };
    }

    fn host() -> Element {
        let closing = use_signal(|| false);
        let placed = use_signal(|| true);
        HOST.with(|h| h.set(Some(Host { closing, placed })));
        let card: zwipe_core::domain::card::Card =
            serde_json::from_str(include_str!("../../zwipe-ui/src/test_support/card.json"))
                .expect("the fixture parses");
        let style = (placed() && !closing()).then(|| "--overlay-z: 1005;".to_owned());
        rsx! {
            CardLift { sd: card.scryfall_data, closing: closing(), style, on_close: |()| {} }
        }
    }

    #[test]
    fn the_card_sets_down_at_the_overlay_place_it_had_open() {
        let mut dom = VirtualDom::new(host);
        dom.rebuild_in_place();
        let open = dioxus_ssr::render(&dom);
        assert_eq!(open.matches("--overlay-z: 1005;").count(), 2, "{open}");

        let mut closing = HOST
            .with(std::cell::Cell::get)
            .expect("the host rendered")
            .closing;
        dom.in_runtime(|| closing.set(true));
        dom.render_immediate_to_vec();
        let setting_down = dioxus_ssr::render(&dom);
        assert!(setting_down.contains("dismissing"), "{setting_down}");
        assert_eq!(
            setting_down.matches("--overlay-z: 1005;").count(),
            2,
            "both layers stay over the sheet: {setting_down}"
        );
    }

    #[test]
    fn the_card_sets_down_over_the_sheet_when_back_closes_it() {
        let mut dom = VirtualDom::new(host);
        dom.rebuild_in_place();
        let Host {
            mut closing,
            mut placed,
        } = HOST.with(std::cell::Cell::get).expect("the host rendered");

        dom.in_runtime(|| placed.set(false));
        dom.render_immediate_to_vec();
        dom.in_runtime(|| closing.set(true));
        dom.render_immediate_to_vec();
        let setting_down = dioxus_ssr::render(&dom);
        assert!(setting_down.contains("dismissing"), "{setting_down}");
        assert_eq!(
            setting_down.matches("--overlay-z: 1005;").count(),
            2,
            "both layers stay over the sheet: {setting_down}"
        );
    }
}
