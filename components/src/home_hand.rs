//! Home's hand: real cards fanned in an arc across the page, one per area, each a link into it.
//! Where one row would draw them narrower than two rows do, the cards stand in two rows instead,
//! the larger half over the rest, each row a fan of its own and the second reaching up over the top
//! row's lower part; a hand of four or fewer stands there as a single strip, or in two balanced
//! rows where the strip would cut a label short. The hand's own width and its labels pick the
//! layout ([`ROWS_JS`]), never the window's. A hand with no card draws nothing.
//!
//! Each card wears a small label chip naming its area, straddling the card's top edge at its left,
//! drawn over the neighboring cards so its words always show.
//!
//! A held card is out of the hand and upright, its chip centered above it saying what the card is
//! ("Last deck modified", "Featured card"), with a button under it naming where it goes ("Open
//! deck"), the only way from a card to its page. In one row a mouse holds the card it is over and
//! a keyboard the card it is on ([`HOVER_JS`]): the card stays held while the pointer is on it,
//! its chips, its button or the room between them, whatever other card lies under that path, and
//! is put back once the pointer has left all of it. Under a mouse the held card leans toward the
//! pointer with the deck page's card tilt and its shine. In one row the card comes out and goes
//! back as a card is pulled from a real hand, never cutting through another ([`MOTION_JS`]).
//! A tap holds a card too, as does a click, Enter or Space on a card nothing holds, at every
//! width; Escape or a press anywhere else puts it back ([`AWAY_JS`]). While a held card is
//! inspected in a card lift the hand keeps its pose, parted or gathered, so the card sets down
//! into its own gap. In two rows a mouse only
//! raises the card it is over and keyboard focus lifts nothing: the card keeps its place and its
//! short label, comes over the faces after it and wears the focus ring, so every resting label
//! still reads. A card held there also gathers the hand: it slides to the middle of the hand's
//! lowest row, upright and a little larger, over a pile of the other cards, with its long label
//! and the name or countdown centered above it.
//!
//! A click, a tap, Enter or Space on the held card inspects it: the hand lets go of it and tells
//! its host, which lifts the card as it lifts any other ([`crate::CardLift`]) with the card's
//! chips over the lift ([`HandLiftLabel`]) and its button under it ([`HandLiftGo`]).
//!
//! The arrow keys and `h` `j` `k` `l` move the keyboard through the hand from anywhere on the
//! page but a field ([`HAND_KEYS_JS`]): left and right to the card before or after, up and down
//! to the other row, or before and after in one row, stopping at the ends. The card they land on
//! is held as a keyboard holds it, Enter lifts it, and focus comes back to it once the lift sets
//! down by a key ([`HAND_REFOCUS`]). Escape puts a card the keyboard holds back and takes focus
//! out of the hand, unless it closes a drawer or sheet open over the hand, which leaves the card
//! held; a card a press holds goes back with focus left on it.
//!
//! A mouse can also pick a card up and drag it about the window, and let go it springs back into
//! its slot without selecting it ([`DRAG_JS`]). A hand of more than [`TWO_ROW_HAND`] cards shows
//! only its first [`TWO_ROW_HAND`] in two rows. The look is the `.home-hand*` rules in `magic.css`.

use std::collections::HashMap;
use std::rc::Rc;

use chrono::{DateTime, Utc};
use dioxus::prelude::*;
use orangui::{Button, ButtonVariant};
use uuid::Uuid;
use zwipe_core::domain::card::scryfall_data::ImageSize;
use zwipe_ui::screens::home::{
    self, Area, CHIP_CHAR_EM, CHIP_FONT_REM, Destination, FanPose, Hand, HandCard,
    ONE_ROW_MOST_REM, RemPx, TWO_ROW_BLEED_REM, TWO_ROW_CHIP_FONT_REM, TWO_ROW_FLOOR_REM,
    TWO_ROW_HAND, TWO_ROW_SHARE, TWO_ROW_TUCK, TwoRowHand, countdown, fan_pose, fan_step,
    gather_head, gather_rows, one_row_fit, one_row_strip, two_row_bounds, two_row_labels,
    two_row_place, two_row_top, two_row_turn_step,
};
use zwipe_ui::shortcuts::{
    CARD_READ_KEYS, CARD_SEARCH_KEY, CardReadKey, HAND_KEYS, HandKey, card_read_key, hand_key,
};

use crate::card_face_buttons::use_label_flip;
use crate::card_tilt::use_card_tilt;
use crate::flippable_card_image::{FlipControls, FlippableCardImage};
use crate::keys::{STACK_DETAILS_CLASS, use_page_keys_through, use_scoped_keys_through};
use crate::sleep::sleep_ms;

/// How often the featured card's countdown ticks, in milliseconds.
const TICK_MS: u32 = 1000;

/// How much a gathered card grows in the two-row hand when both rows hold cards. Its bottom stays
/// on the lowest row's, so it reaches 1.3 cards up into the 1.6 cards of height the two rows take
/// (the second row tucks 0.4 of a card under the first). The hand's top padding adds what its
/// chips need past the rest.
const GATHER_SCALE: f64 = 1.3;

/// How much a gathered card grows in the two-row hand when only its top row holds cards: not at
/// all, since one row leaves no height to grow into.
const GATHER_SCALE_TOP_ONLY: f64 = 1.0;

/// How far each card in the two-row hand's gathered pile turns about its bottom, in degrees, by
/// its place in the hand, so their top corners fan out from behind the card on top as a loose
/// stack does.
const PILE_TURNS: [f64; TWO_ROW_HAND] = [-2.0, 1.5, -1.0, 2.5, -1.5, 1.0, -2.5, 2.0];

/// Sizes each label chip to its words, installed once per page as `window.__zwipeHandChips` and
/// run again for each chip that mounts.
///
/// A chip draws both its wordings on top of each other, so its own size is set rather than
/// taken from its words: each wording's box goes on the chip's layer as `--short-w`, `--short-h`,
/// `--full-w` and `--full-h` (layout pixels, untouched by the lift's scale), with the chip's
/// padding and border as `--chip-edge-x` and `--chip-edge-y`, and kept up to date as fonts load
/// or the card resizes. Lifting a card then eases the chip from one size to the other. The
/// featured card's countdown sits beside its chip in the same layer, so its width goes there too,
/// as `--count-w`, to center the two as a pair (in two rows, to keep the stacked pair on the
/// screen). The chips' type is smaller in two rows, so a switch of layout sizes them again.
const CHIP_FIT_JS: &str = r"if (!window.__zwipeHandChips) {
  const px = (cs, a, b) => parseFloat(cs[a]) + parseFloat(cs[b]);
  const fit = (t) => {
    const layer = t.closest('.home-hand-labels');
    if (!t.isConnected || !layer) { ro.unobserve(t); return; }
    if (t.classList.contains('home-hand-countdown')) {
      layer.style.setProperty('--count-w', t.offsetWidth + 'px');
      return;
    }
    const key = t.classList.contains('home-hand-chip-full') ? 'full' : 'short';
    layer.style.setProperty('--' + key + '-w', t.offsetWidth + 'px');
    layer.style.setProperty('--' + key + '-h', t.offsetHeight + 'px');
    const cs = getComputedStyle(t.parentElement);
    layer.style.setProperty('--chip-edge-x', px(cs, 'paddingLeft', 'paddingRight') + px(cs, 'borderLeftWidth', 'borderRightWidth') + 'px');
    layer.style.setProperty('--chip-edge-y', px(cs, 'paddingTop', 'paddingBottom') + px(cs, 'borderTopWidth', 'borderBottomWidth') + 'px');
  };
  const ro = new ResizeObserver((entries) => { for (const e of entries) fit(e.target); });
  const seen = new WeakSet();
  window.__zwipeHandChips = () => {
    for (const t of document.querySelectorAll('.home-hand-chip-short, .home-hand-chip-full, .home-hand-countdown')) {
      if (!seen.has(t)) { seen.add(t); ro.observe(t); }
    }
  };
}
window.__zwipeHandChips();";

/// Picks each hand's layout and measures its cards, installed once per page as
/// `window.__zwipeHandRows`, which fits every hand it has not met, and run again as each hand
/// mounts.
///
/// A hand stands in one row (`data-rows="1"` on the hand) when its cards there draw at least as
/// wide as two rows aim to draw them, as [`home::rows`] works it out from `data-fit`
/// ([`fit_data`]) and the width the hand's parent gives it, less the hand's own side padding.
/// Otherwise it stands in two rows (`data-rows="2"`). A hand whose `data-fit` carries a single
/// strip's sum stands there as that strip, or split into two balanced rows (`data-split`) when the
/// strip's labels would leave its cards under the floor, where it cuts them short
/// ([`home::TwoRowHand::shows_labels`]). The tests read only the parent and the labels, never what
/// the layout they pick draws, so it cannot flip back and forth.
///
/// The labels' widths are taken from the words as drawn: a resting label wider than its
/// characters at the assumed advance, by more than the pixel its measure rounds by, tells its
/// card by how many em (`--label-over`, on a card the next one covers), and the hand how many em each row runs over (`--over-a` the one row or the
/// top row, `--over-b` the second), which the stylesheet widens the strips by and the layout tests
/// count. A split hand's cards say their row and whether the next card covers them as
/// `--row-split` and `--covered-split`. Each card the next one covers also takes the strip it shows (`--strip-px`), which caps
/// its resting label, so no face or theme lets a card cover a label.
///
/// Each card then takes how far it may reach past its slot on either side and stay `EDGE` px
/// inside the hand (`--room-left`, `--room-right`), which bounds how far its lifted chips travel
/// to stay centered, and how far its slot's middle sits from the hand's (`--gather-dx`), which a
/// gathered two-row hand moves it by. The two-row strips share the hand's spare width, a length
/// only the hand's box resolves, so the slots are measured rather than worked out.
///
/// A hand is fitted as it mounts, and one that takes another's place under the same parent as it
/// enters the page, from an observer on that parent, so before the browser draws it. That one takes
/// the layout the hand before it stood in before anything is measured, so no layout pass finds the
/// page shorter for a moment, which can scroll a page that is down past the hand. magic.css
/// keeps a hand that has no `data-rows` yet hidden for at most a second. It is fitted again when
/// its cards, their styles or their labels' sizes change, when the window resizes or turns, and
/// when its own box or its parent's width changes. A fit that fails still marks the hand, in two
/// rows, which hold any hand. Every write is skipped when it would change nothing, so the
/// observers settle.
///
/// Two frames after its first fit a hand takes `data-placed`, which lets its cards ease, so the
/// first layout a hand gets, and the chip sizes that follow it, are drawn at once rather than
/// eased into from the stylesheet's default pose. A hand whose cards are swapped for others loses
/// it until it is fitted again; a resize of a placed hand still eases.
const ROWS_JS: &str = r"if (!window.__zwipeHandRows) {
  const EDGE = 8;
  const hands = document.getElementsByClassName('home-hand');
  const seen = new WeakSet(), settling = new WeakMap(), sizes = new WeakMap(), inks = new WeakMap(), stood = new WeakMap();
  const put = (el, name, value) => {
    if (el.style.getPropertyValue(name) === (value ?? '')) return;
    if (value === null) el.style.removeProperty(name);
    else el.style.setProperty(name, value);
  };
  const num = (el, name) => parseFloat(el.style.getPropertyValue(name)) || 0;
  const sides = (cs) => parseFloat(cs.paddingLeft) + parseFloat(cs.paddingRight);
  const excess = (li, charEm) => {
    const words = li.querySelector('.home-hand-chip-short');
    const size = words ? parseFloat(getComputedStyle(words).fontSize) : 0;
    if (size && words.scrollWidth) inks.set(li, Math.max(0, (words.scrollWidth - 1) / size - num(li, '--label-ch') * charEm));
    return inks.get(li) || 0;
  };
  const place = (hand) => {
    const box = hand.parentElement;
    if (!hand.isConnected || !box) return;
    const before = hand.dataset.rows ? null : stood.get(box);
    if (before) {
      hand.dataset.rows = before.rows;
      hand.toggleAttribute('data-split', before.split);
    }
    const root = parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
    const [perCard, fixedRem, fixedPx, least, most, share, bleed, charEm, font, stripPer, stripRem, stripPx, floor, fontTwo] = (hand.dataset.fit || '').split(' ').map(parseFloat);
    const room = box.clientWidth - sides(getComputedStyle(box)) - sides(getComputedStyle(hand));
    const over = new Map();
    let row = 0, strip = 0;
    for (const li of hand.children) {
      const em = excess(li, charEm);
      over.set(li, em);
      if (num(li, '--covered')) row += em;
      if (num(li, '--covered-two')) strip += em;
    }
    const wide = room + 2 * bleed * root;
    const card = (room - fixedRem * root - fixedPx - row * font * root) / perCard;
    const aim = Math.min(most * root, Math.max(least * root, share * wide));
    const rows = card >= aim ? '1' : '2';
    const split = rows === '2' && stripPer > 0 && (wide - stripRem * root - stripPx - strip * fontTwo * root) / stripPer < floor * root;
    if (hand.dataset.rows !== rows) hand.dataset.rows = rows;
    if (hand.hasAttribute('data-split') !== split) hand.toggleAttribute('data-split', split);
    stood.set(box, { rows, split });
    const flag = rows === '1' ? '--covered' : split ? '--covered-split' : '--covered-two';
    const second = split ? '--row-split' : '--row-two';
    const sums = [0, 0];
    for (const [li, em] of over) {
      const covered = num(li, flag) > 0;
      put(li, '--label-over', covered && em ? em.toFixed(3) : null);
      if (covered) sums[rows === '2' && num(li, second) ? 1 : 0] += em;
    }
    put(hand, '--over-a', sums[0] ? sums[0].toFixed(3) : null);
    put(hand, '--over-b', sums[1] ? sums[1].toFixed(3) : null);
    const r = hand.getBoundingClientRect();
    for (const li of hand.children) {
      const c = li.getBoundingClientRect();
      if (!c.width) continue;
      put(li, '--room-left', Math.max(0, Math.floor(c.left - r.left) - EDGE) + 'px');
      put(li, '--room-right', Math.max(0, Math.floor(r.right - c.right) - EDGE) + 'px');
      put(li, '--gather-dx', Math.round((r.left + r.right - c.left - c.right) * 5) / 10 + 'px');
      const next = num(li, flag) > 0 ? li.nextElementSibling?.getBoundingClientRect() : null;
      put(li, '--strip-px', next?.width ? (next.left - c.left).toFixed(2) + 'px' : null);
    }
  };
  const settle = (hand, fresh) => {
    if (hand.hasAttribute('data-placed') || (settling.has(hand) && !fresh)) return;
    const turn = {};
    settling.set(hand, turn);
    requestAnimationFrame(() => requestAnimationFrame(() => {
      if (settling.get(hand) !== turn) return;
      settling.delete(hand);
      hand.toggleAttribute('data-placed', true);
    }));
  };
  const fit = (hand) => {
    try {
      place(hand);
    } catch {
      if (hand.isConnected && !hand.dataset.rows) hand.dataset.rows = '2';
    }
    settle(hand, false);
  };
  const changes = new MutationObserver((records) => {
    const touched = new Set();
    for (const m of records) {
      const t = m.target;
      if (!(t instanceof Element)) continue;
      if (m.type === 'childList' && t.classList.contains('home-hand')) {
        t.removeAttribute('data-placed');
        settle(t, true);
      }
      const own = t.classList.contains('home-hand') || t.classList.contains('home-hand-labels') || t.parentElement?.classList.contains('home-hand');
      const hand = own ? t.closest('.home-hand') : null;
      if (hand) touched.add(hand);
    }
    for (const hand of touched) fit(hand);
  });
  const boxes = new ResizeObserver((entries) => {
    for (const e of entries) {
      const own = e.target.classList.contains('home-hand');
      const size = e.contentRect.width + (own ? ' ' + e.contentRect.height : '');
      if (sizes.get(e.target) === size) continue;
      sizes.set(e.target, size);
      if (own) fit(e.target);
      else for (const hand of hands) if (hand.parentElement === e.target) fit(hand);
    }
  });
  const scan = () => {
    for (const hand of hands) {
      if (seen.has(hand)) continue;
      fit(hand);
      seen.add(hand);
      changes.observe(hand, { attributes: true, attributeFilter: ['style', 'data-fit'], childList: true, subtree: true });
      boxes.observe(hand);
      if (!hand.parentElement) continue;
      boxes.observe(hand.parentElement);
      arrivals.observe(hand.parentElement, { childList: true });
    }
  };
  const arrivals = new MutationObserver(scan);
  addEventListener('resize', () => { for (const hand of hands) fit(hand); });
  window.__zwipeHandRows = scan;
}
window.__zwipeHandRows();";

/// Lets a mouse grab a hand card and drag it about the window, installed once per page.
///
/// Pressing a linked card and moving past `START` px picks it up: the card goes on a fixed box
/// over its slot (`--drag-left`, `--drag-top`, `--drag-width`) marked `data-drag="held"`, and
/// follows the pointer as `--drag-x` and `--drag-y`, held at the point it was grabbed
/// (`--grab-x`, `--grab-y`, from the card's bottom center). The first frame measures how far the
/// card moved since the press (the hand parting or the lift finishing at once) and takes that
/// back, so the point that was pressed stays under the pointer from the start, leaning with the pointer's sideways
/// speed as `--drag-lean`, at most `MOST` degrees. Letting go, Escape, a cancel, leaving the
/// window or the window losing focus sends it home: `data-drag="back"` while it travels back,
/// then into the hand again. In two rows it springs back over `BACK` ms. In one row the hand
/// stays parted at the card ([`MOTION_JS`]) and the card flies back to its place out of the hand
/// on one straight eased path, in front of the hand the whole way, between `FLY_LEAST` and
/// `FLY_MOST` ms by how far it has to go. Landed, the card is held
/// if the pointer is on it, and otherwise goes back in as a held card does. The click a drag ends
/// in is eaten, so it never goes; a
/// press without the move is a plain click. Touch, pen, other buttons, modifier keys, a
/// held card's button and `prefers-reduced-motion` never drag. Under
/// `prefers-reduced-motion` the move only takes focus off the pressed card, so the card the press
/// lifted drops and the one under the pointer is the only one lifted. magic.css draws it.
const DRAG_JS: &str = r"if (!window.__zwipeHandDrag) {
  window.__zwipeHandDrag = true;
  const START = 6, MOST = 8, BACK = 440, FLY_LEAST = 340, FLY_MOST = 640, ROOT = document.documentElement;
  const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
  for (const [name, syntax, initialValue] of [['--drag-x', '<length>', '0px'], ['--drag-y', '<length>', '0px'], ['--drag-lean', '<angle>', '0deg']]) {
    try { CSS.registerProperty({ name, syntax, inherits: false, initialValue }); } catch {}
  }
  let d = null, eat = false, flying = 0;
  const hold = (e) => e.preventDefault();
  const center = (el) => {
    const r = el.getBoundingClientRect();
    return [r.left + r.width / 2, r.top + r.height / 2];
  };
  const frame = () => {
    d.raf = 0;
    const s = d.link.style;
    if (!d.fix) {
      s.setProperty('--drag-x', '0px');
      s.setProperty('--drag-y', '0px');
      s.setProperty('--drag-lean', '0deg');
      const [cx, cy] = center(d.link), r = d.li.getBoundingClientRect();
      const give = parseFloat(d.li.style.getPropertyValue('--give')) || 0;
      d.fix = [cx - d.c0[0], cy - d.c0[1]];
      s.setProperty('--grab-x', d.x0 + d.fix[0] - r.left - r.width / 2 - give + 'px');
      s.setProperty('--grab-y', d.y0 + d.fix[1] - r.bottom + 'px');
    }
    d.v *= 0.8;
    d.lean += (Math.max(-MOST, Math.min(MOST, d.v * 6)) - d.lean) * 0.25;
    s.setProperty('--drag-x', d.x - d.x0 - d.fix[0] + 'px');
    s.setProperty('--drag-y', d.y - d.y0 - d.fix[1] + 'px');
    s.setProperty('--drag-lean', d.lean.toFixed(2) + 'deg');
    if (Math.abs(d.lean) > 0.05 || Math.abs(d.v) > 0.01) d.raf = requestAnimationFrame(frame);
  };
  const pick = () => {
    const { li, link } = d, r = li.getBoundingClientRect(), s = link.style;
    s.setProperty('--drag-left', r.left + 'px');
    s.setProperty('--drag-top', r.top + 'px');
    s.setProperty('--drag-width', r.width + 'px');
    s.setProperty('--grab-x', d.x0 - r.left - r.width / 2 + 'px');
    s.setProperty('--grab-y', d.y0 - r.bottom + 'px');
    if (li.contains(document.activeElement)) document.activeElement.blur();
    getSelection()?.removeAllRanges();
    li.dataset.drag = 'held';
    ROOT.classList.add('home-hand-dragging');
    try { d.hand.setPointerCapture(d.id); } catch {}
    addEventListener('wheel', hold, { passive: false });
    d.held = true;
  };
  const land = (li, link, x, y) => {
    flying--;
    if (!flying && !d?.held) removeEventListener('wheel', hold);
    delete li.dataset.drag;
    for (const v of ['--drag-left', '--drag-top', '--drag-width', '--grab-x', '--grab-y']) link.style.removeProperty(v);
    const r = link.getBoundingClientRect();
    const on = x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;
    if (on && li.parentElement?.dataset.rows === '1') window.__zwipeHandHover?.set?.(li);
  };
  const fly = (link, x, y, lean) => {
    const ms = Math.min(FLY_MOST, Math.max(FLY_LEAST, 260 + Math.hypot(x, y) * 0.6));
    const one = (name, from, to, unit) => [{ [name]: from + unit, easing: 'cubic-bezier(0.3, 0, 0.25, 1)' }, { [name]: to + unit }];
    return [one('--drag-x', x, 0, 'px'), one('--drag-y', y, 0, 'px'), one('--drag-lean', lean, 0, 'deg')].map((f) => link.animate(f, { duration: ms }));
  };
  const home = () => {
    if (!d) return;
    const { li, link, hand, id, held, raf } = d;
    const fix = d.fix || [0, 0];
    const x = d.x - d.x0 - fix[0], y = d.y - d.y0 - fix[1], px = d.x, py = d.y, lean = d.lean;
    d = null;
    if (!held) return;
    eat = true;
    flying++;
    cancelAnimationFrame(raf);
    try { hand.releasePointerCapture(id); } catch {}
    ROOT.classList.remove('home-hand-dragging');
    li.dataset.drag = 'back';
    for (const v of ['--drag-x', '--drag-y', '--drag-lean']) link.style.removeProperty(v);
    if (hand.dataset.rows !== '1') { setTimeout(() => land(li, link, px, py), BACK); return; }
    if (still()) { land(li, link, px, py); return; }
    const flights = fly(link, x, y, lean);
    Promise.all(flights.map((a) => a.finished)).catch(() => {}).then(() => land(li, link, px, py));
  };
  document.addEventListener('pointerdown', (e) => {
    eat = false;
    if (d || e.pointerType !== 'mouse' || e.button !== 0 || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey) return;
    if (e.target instanceof Element && e.target.closest('.home-hand-go')) return;
    const li = e.target instanceof Element ? e.target.closest('.home-hand-card') : null;
    const link = li?.querySelector(':scope > .home-hand-link');
    if (!link || li.dataset.drag) return;
    d = { li, link, hand: li.parentElement, id: e.pointerId, x0: e.clientX, y0: e.clientY, x: e.clientX, y: e.clientY, t: e.timeStamp, v: 0, lean: 0, held: false, raf: 0, still: still(), c0: center(link), fix: null };
  });
  document.addEventListener('pointermove', (e) => {
    if (!d || e.pointerId !== d.id) return;
    if (!d.held) {
      if (Math.hypot(e.clientX - d.x0, e.clientY - d.y0) <= START) return;
      if (d.still) {
        if (d.li.contains(document.activeElement)) document.activeElement.blur();
        d = null;
        return;
      }
      pick();
    }
    if (e.clientX < 0 || e.clientY < 0 || e.clientX >= innerWidth || e.clientY >= innerHeight) { home(); return; }
    d.v = d.v * 0.5 + (e.clientX - d.x) / Math.max(1, e.timeStamp - d.t) * 0.5;
    d.x = e.clientX;
    d.y = e.clientY;
    d.t = e.timeStamp;
    if (!d.raf) d.raf = requestAnimationFrame(frame);
  });
  document.addEventListener('pointerup', (e) => {
    if (d && e.pointerId === d.id) home();
    if (eat) setTimeout(() => { eat = false; });
  });
  document.addEventListener('pointercancel', home);
  addEventListener('blur', home);
  document.addEventListener('keydown', (e) => {
    if (!d?.held) return;
    e.preventDefault();
    if (e.key === 'Escape') home();
  }, true);
  addEventListener('click', (e) => {
    if (!eat) return;
    eat = false;
    e.preventDefault();
    e.stopPropagation();
  }, true);
  document.addEventListener('selectstart', (e) => { if (d) e.preventDefault(); });
}";

/// Returns whether the Escape just pressed found an overlay open over the hand, which that Escape
/// closes ([`AWAY_JS`] notes it as the key goes down, before anything closes).
const ESC_CLOSES_OVERLAY_JS: &str = "return !!window.__zwipeEscClosesOverlay;";

/// Puts the selected card back when a press lands anywhere but its card, installed once per
/// page. The card's button sits in the card's list item, so a press on it is not one. The press
/// lowers the card the way leaving its focus does: it blurs the card's link, or, when the link
/// never took focus, sends the hand the focusout itself. The press then goes on to whatever it
/// landed on.
///
/// Focus moving between a card's link and its button never leaves the card, so that focusout is
/// stopped on its way down and the hand, which lowers a card on any focusout it hears, never
/// hears it.
const AWAY_JS: &str = r"if (!window.__zwipeHandAway) {
  window.__zwipeHandAway = true;
  document.addEventListener('pointerdown', (e) => {
    const card = document.querySelector('ul.home-hand[data-selected] > .lifted');
    if (!card || card.contains(e.target)) return;
    if (card.contains(document.activeElement)) document.activeElement.blur();
    else card.dispatchEvent(new FocusEvent('focusout', { bubbles: true }));
  }, true);
  document.addEventListener('focusout', (e) => {
    const card = e.target instanceof Element ? e.target.closest('.home-hand-card') : null;
    if (card && e.relatedTarget instanceof Node && card.contains(e.relatedTarget)) e.stopPropagation();
  }, true);
  window.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') window.__zwipeEscClosesOverlay = !!document.querySelector('.bottom-sheet.show, .alert-dialog[data-state=open], .hint-popover[data-state=open]');
  }, true);
}";

/// Tells the hand which card a mouse or a keyboard holds, installed once per page as
/// `window.__zwipeHandHover`: each run of the script takes over the telling, and sends the held
/// card's place in the hand, or -1 for none, each time it changes. Only a hand in one row holds
/// cards this way.
///
/// A mouse holds the card it is over. Once held, a card keeps the pointer for as long as it is in
/// the card's safe area, whatever lies under it there: the card's face, and the two bands that
/// join the face to its chips above and to its button below, each as wide as the face and what it
/// joins and `PAD` px past every edge. Outside the safe area the card is still held while the
/// pointer is on its own slot in the hand; anywhere else the card under the pointer takes over, or
/// none. A click in the safe area that lands on another card goes to the held card. A pointer that
/// leaves the window and a card picked up by a drag let go of the card. Touch and pen hold
/// nothing.
///
/// While a card lift is over the page the pointer changes nothing. As the lift goes,
/// `__zwipeHandHover.settle` picks the card held from then on: the one a keyboard's focus is back
/// on, else the one the mouse is over, else none. It returns that card's place, or -1.
///
/// A keyboard holds the card whose link it moves focus to, until focus leaves the card; a link
/// focused by a press holds nothing. A mouse takes over from the keyboard only by reaching a card.
///
/// A lift a press sets down leaves focus out of the hand: the focus a lift hands back to the card
/// it was opened from by a key is dropped when the last input was a press on the lift, which would
/// otherwise pull the card out with nothing holding it.
const HOVER_JS: &str = r"if (!window.__zwipeHandHover) {
  const H = window.__zwipeHandHover = { li: null, tell: null, keyed: false };
  const PAD = 6;
  let keys = false, at = null, onLift = false;
  const set = H.set = (li, keyed) => {
    if (H.li === li) return;
    H.li = li;
    H.keyed = !!li && !!keyed;
    if (H.tell) H.tell(li ? Array.prototype.indexOf.call(li.parentElement.children, li) : -1);
  };
  const cardOf = (t) => {
    const li = t instanceof Element ? t.closest('ul.home-hand > .home-hand-card') : null;
    return li && li.parentElement.dataset.rows === '1' && !li.dataset.drag && li.querySelector(':scope > .home-hand-link') ? li : null;
  };
  const box = (el) => { const r = el.getBoundingClientRect(); return r.width && r.height ? r : null; };
  const within = (left, right, top, bottom, x, y) => x >= left - PAD && x <= right + PAD && y >= top - PAD && y <= bottom + PAD;
  const safe = (li, x, y) => {
    if (!li.isConnected || li.dataset.drag) return false;
    const faceEl = li.querySelector(':scope > .home-hand-link > .home-hand-face'), face = faceEl && box(faceEl);
    if (!face) return false;
    if (within(face.left, face.right, face.top, face.bottom, x, y)) return true;
    for (const el of li.querySelectorAll(':scope > .home-hand-labels .stat-chip, :scope > .home-hand-go > .home-hand-go-row')) {
      const r = box(el);
      if (!r) continue;
      const above = r.top < face.top;
      if (within(Math.min(r.left, face.left), Math.max(r.right, face.right), above ? r.top : face.bottom, above ? face.top : r.bottom, x, y)) return true;
    }
    return false;
  };
  const lifted = () => document.querySelector('.card-lift');
  H.settle = () => {
    const focus = keys && document.activeElement?.matches('.home-hand-link') ? cardOf(document.activeElement) : null;
    const under = !focus && at ? cardOf(document.elementFromPoint(at[0], at[1])) : null;
    const li = focus || (at && H.li && safe(H.li, at[0], at[1]) ? H.li : under);
    H.li = li;
    H.keyed = !!focus;
    return li ? Array.prototype.indexOf.call(li.parentElement.children, li) : -1;
  };
  document.addEventListener('pointerdown', (e) => {
    at = e.pointerType === 'mouse' ? [e.clientX, e.clientY] : null;
  }, true);
  document.addEventListener('pointermove', (e) => {
    if (e.pointerType !== 'mouse') return;
    at = [e.clientX, e.clientY];
    if (lifted()) return;
    if (H.li?.dataset.drag) { set(null); return; }
    if (e.buttons) return;
    if (H.li && (safe(H.li, e.clientX, e.clientY) || (e.target instanceof Node && H.li.contains(e.target)))) { H.keyed = false; return; }
    const li = cardOf(e.target);
    if (li || !H.keyed) set(li);
  }, { passive: true });
  document.documentElement.addEventListener('pointerleave', (e) => {
    if (e.pointerType !== 'mouse') return;
    at = null;
    if (!H.keyed) set(null);
  });
  document.addEventListener('click', (e) => {
    const li = H.li;
    if (!li || H.keyed || !e.isTrusted || !(e.target instanceof Element) || li.contains(e.target)) return;
    if (!e.target.closest('ul.home-hand') || !safe(li, e.clientX, e.clientY)) return;
    e.preventDefault();
    e.stopPropagation();
    li.querySelector(':scope > .home-hand-link')?.click();
  }, true);
  document.addEventListener('keydown', () => { keys = true; onLift = false; }, true);
  document.addEventListener('pointerdown', (e) => {
    keys = false;
    onLift = e.target instanceof Element && !!e.target.closest('.card-lift');
  }, true);
  document.addEventListener('focusin', (e) => {
    if (onLift && e.target instanceof Element && e.target.matches('.home-hand-link')) { e.target.blur(); return; }
    const li = keys && e.target instanceof Element && e.target.matches('.home-hand-link') ? cardOf(e.target) : null;
    if (li) set(li, true);
  });
  document.addEventListener('focusout', (e) => {
    if (H.keyed && H.li && !(e.relatedTarget instanceof Node && H.li.contains(e.relatedTarget))) set(null);
  });
}
window.__zwipeHandHover.li = null;
window.__zwipeHandHover.tell = (index) => dioxus.send(index);";

/// Moves a one-row hand's held card in and out of the hand the way a card is pulled from a real
/// hand, installed once per page as `window.__zwipeHandMotion`, which takes in every hand it has
/// not met, and run again as each hand mounts.
///
/// Out, the card turns upright, rises and grows (`data-lift="out"`) while the hand parts at it:
/// the card and those before it move left, the ones after it right, each as `--give` on its item.
/// magic.css runs all of it over one transition on one curve, so the card travels a single eased
/// path and its neighbors part on the same clock. The parting is the least that clears the card's
/// face and chip from every later card's (`GAP` px apart) by the time the card is `CLEAR` of the
/// way out. The card before it moves with it, so the card never runs under that card's chip. A
/// card near the hand's edge moves only as far as the hand has room; where that is not enough,
/// the later cards move on regardless. Going back runs the same path in reverse as the hand
/// closes.
///
/// A card changes its place in the stack (`data-over`, the front) only in a frame where its face
/// and chip, as drawn in that frame and the one before, lie clear of every card it passes, so no
/// face ever cuts through another. Each frame while a change waits, the script measures the drawn
/// faces; one that never comes clear changes once everything has stopped. Going up the card comes
/// to the front part way out, as soon as it is clear. Going back, a card that is clear where it
/// stands takes its place in the stack as it sets off, since the way down is quick to leave the
/// stretch where it is clear.
///
/// A card asked back mid-way turns back from where it is. Another card waits only while a card
/// going back is still in front, then starts up as that one finishes its way home. A card is held
/// when it wears `lifted`, holds focus or the mouse holds it ([`HOVER_JS`]). A card being dragged
/// ([`DRAG_JS`]) is held until it lands, the hand parted at it the whole way, and its change of
/// place in the stack waits for it to be clear however long that takes, even standing still.
/// Under `prefers-reduced-motion` the card switches between its place and the front, and the hand
/// between closed and parted, with no slide; in two rows nothing here moves.
const MOTION_JS: &str = r"if (!window.__zwipeHandMotion) {
  const CLEAR = 0.85, GAP = 3, STEP = 2, EDGE = 2, CHIP_REM = 0.8;
  const states = new WeakMap(), seen = new WeakSet();
  const hands = document.getElementsByClassName('home-hand');
  const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
  const cards = (hand) => [...hand.children].filter((li) => li.classList.contains('home-hand-card'));
  const rootPx = () => parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
  const wanted = (hand) => {
    if (hand.dataset.rows !== '1') return null;
    const drag = hand.querySelector(':scope > .home-hand-card[data-drag]');
    if (drag) return drag;
    const hover = window.__zwipeHandHover?.li;
    return hand.querySelector(':scope > .home-hand-card.lifted') || hand.querySelector(':scope > .home-hand-card:focus-within') || (hover?.parentElement === hand ? hover : null);
  };
  const corners = (w, h, chip) => [[-w / 2, 0], [w / 2, 0], [w / 2, -h - chip], [-w / 2, -h - chip]];
  const outRem = (hand) => parseFloat(getComputedStyle(hand).getPropertyValue('--out-rise')) || 0;
  const path = (li, root, grow, p, dx) => {
    const r = li.getBoundingClientRect(), w = r.width, h = r.height;
    const turn = (parseFloat(li.style.getPropertyValue('--turn')) || 0) * Math.PI / 180;
    const drop = (parseFloat(li.style.getPropertyValue('--drop')) || 0) * root;
    const a = turn * (1 - p), rise = p * (drop + outRem(li.parentElement) * root), scale = 1 + p * (grow - 1);
    const ox = r.left + w / 2 + dx, oy = r.bottom + drop, c = Math.cos(a), s = Math.sin(a);
    return corners(w, h, CHIP_REM * root).map(([x, y]) => [x * scale, y * scale - rise])
      .map(([x, y]) => [ox + x * c - y * s, oy + x * s + y * c]);
  };
  const drawn = (li, root) => {
    const el = li.querySelector(':scope > .home-hand-link, :scope > .home-hand-face');
    if (!el) return null;
    const r = li.getBoundingClientRect(), w = el.offsetWidth, h = el.offsetHeight;
    const t = getComputedStyle(el).transform, m = new DOMMatrix(t === 'none' ? undefined : t);
    return corners(w, h, CHIP_REM * root).map(([x, y]) => {
      const q = m.transformPoint(new DOMPoint(x, y));
      return [r.left + w / 2 + q.x, r.top + h + q.y];
    });
  };
  const moved = (q, dx) => q.map(([x, y]) => [x + dx, y]);
  const apart = (a, b) => {
    for (const p of [a, b]) for (let i = 0; i < p.length; i++) {
      const [x1, y1] = p[i], [x2, y2] = p[(i + 1) % p.length];
      const nx = y2 - y1, ny = x1 - x2, len = Math.hypot(nx, ny) || 1;
      const span = (q) => { const d = q.map(([x, y]) => (x * nx + y * ny) / len); return [Math.min(...d), Math.max(...d)]; };
      const [amin, amax] = span(a), [bmin, bmax] = span(b);
      if (amax + GAP <= bmin || bmax + GAP <= amin) return true;
    }
    return false;
  };
  const parting = (hand, li) => {
    const list = cards(hand), at = list.indexOf(li);
    if (at < 0) return null;
    const root = rootPx(), grow = parseFloat(getComputedStyle(hand).getPropertyValue('--lift-grow')) || 1;
    const box = hand.getBoundingClientRect();
    const rest = list.map((c) => path(c, root, grow, 0, 0)), full = path(li, root, grow, 1, 0);
    const left = rest.map((q) => Math.max(0, Math.min(...q.map((p) => p[0])) - box.left - EDGE));
    const right = rest.map((q) => Math.max(0, box.right - EDGE - Math.max(...q.map((p) => p[0]))));
    left[at] = Math.min(left[at], Math.max(0, Math.min(...full.map((p) => p[0])) - box.left - EDGE));
    const most = Math.min(left[at], at > 0 ? left[at - 1] : Infinity);
    const width = li.getBoundingClientRect().width;
    for (const bound of [true, false]) {
      for (let s = 0; s <= 3 * width / CLEAR; s += STEP) {
        const l = Math.min(s / 2, most), r = s - l;
        const give = list.map((_, k) => k < at - 1 ? -Math.min(l, left[k]) : k <= at ? -l : bound ? Math.min(r, right[k]) : r);
        const out = path(li, root, grow, CLEAR, give[at] * CLEAR);
        if (list.every((_, k) => k <= at || apart(out, moved(rest[k], give[k] * CLEAR)))) return give;
      }
    }
    return null;
  };
  const part = (hand, li) => {
    const give = li ? parting(hand, li) : null;
    cards(hand).forEach((c, k) => {
      const g = give ? give[k] : 0;
      if (g) c.style.setProperty('--give', g.toFixed(1) + 'px');
      else c.style.removeProperty('--give');
    });
  };
  const state = (hand) => {
    if (!states.has(hand)) states.set(hand, { cur: null, raf: 0, prev: null, at: 0 });
    return states.get(hand);
  };
  const order = (list, li, over) => (over ? list.length : 0) + list.indexOf(li);
  const passes = (list, quads, li, over) => list.every((o, k) => {
    if (o === li) return true;
    const ko = order(list, o, o.hasAttribute('data-over'));
    if ((order(list, li, li.hasAttribute('data-over')) > ko) === (order(list, li, over) > ko)) return true;
    const a = quads[list.indexOf(li)], b = quads[k];
    return !a || !b || apart(a, b);
  });
  const tick = (hand, now) => {
    const m = state(hand);
    m.raf = 0;
    if (!hand.isConnected || hand.dataset.rows !== '1') return;
    if (wanted(hand) !== m.cur) update(hand);
    const list = cards(hand), root = rootPx(), quads = list.map((li) => drawn(li, root));
    const prev = m.prev && m.prev.length === quads.length && now - m.at < 50 ? m.prev : quads;
    m.prev = quads;
    m.at = now;
    const moving = list.some((li) => li.dataset.drag || li.querySelector(':scope > .home-hand-link, :scope > .home-hand-face')?.getAnimations().length);
    const waiting = list.filter((li) => li.hasAttribute('data-over') !== (li.dataset.lift === 'out'));
    for (const li of waiting) {
      const over = li.dataset.lift === 'out';
      if (!moving || (passes(list, quads, li, over) && passes(list, prev, li, over))) li.toggleAttribute('data-over', over);
    }
    if (waiting.length || moving || wanted(hand) !== m.cur) kick(hand);
  };
  const kick = (hand) => {
    const m = state(hand);
    if (!m.raf) m.raf = requestAnimationFrame((now) => tick(hand, now));
  };
  const home = (li) => {
    delete li.dataset.lift;
    li.removeAttribute('data-over');
  };
  const update = (hand) => {
    const m = state(hand), list = cards(hand);
    if (hand.dataset.rows !== '1') {
      for (const li of list) {
        home(li);
        li.style.removeProperty('--give');
      }
      m.cur = null;
      return;
    }
    if (m.cur && m.cur.parentElement !== hand) {
      home(m.cur);
      m.cur = null;
      part(hand, null);
    }
    const want = wanted(hand);
    if (still()) {
      if (m.cur !== want) {
        if (m.cur) home(m.cur);
        m.cur = want;
        if (want) {
          want.dataset.lift = 'out';
          want.setAttribute('data-over', '');
        }
      }
      part(hand, want);
      return;
    }
    if (m.cur !== want) {
      if (m.cur) {
        const root = rootPx(), quads = list.map((li) => drawn(li, root));
        if (passes(list, quads, m.cur, false)) m.cur.removeAttribute('data-over');
        delete m.cur.dataset.lift;
        m.cur = null;
        part(hand, null);
      }
      if (want && !list.some((li) => li !== want && li.hasAttribute('data-over'))) {
        m.cur = want;
        want.dataset.lift = 'out';
        part(hand, want);
      }
    }
    kick(hand);
  };
  const watch = new MutationObserver((records) => {
    const touched = new Set();
    for (const r of records) {
      const hand = r.target instanceof Element ? r.target.closest('ul.home-hand') : null;
      if (hand) touched.add(hand);
    }
    for (const hand of touched) update(hand);
  });
  const all = () => { for (const hand of hands) if (seen.has(hand)) update(hand); };
  document.addEventListener('focusin', all);
  document.addEventListener('focusout', () => queueMicrotask(all));
  window.__zwipeHandMotion = () => {
    for (const hand of hands) {
      if (seen.has(hand) || hand.tagName !== 'UL') continue;
      seen.add(hand);
      watch.observe(hand, { attributes: true, attributeFilter: ['class', 'data-rows', 'data-drag'], childList: true, subtree: true });
      update(hand);
    }
  };
}
window.__zwipeHandMotion();";

/// Moves the keyboard through the hand, installed once per page as `window.__zwipeHandKeys`, which
/// takes a [`HandKey`]'s name ([`step_name`]). It moves focus to the next card's link, so the card
/// is held as a keyboard's focus holds it ([`HOVER_JS`]) and comes out as [`MOTION_JS`] moves a
/// held card. It starts from the card focus is on, else the card a mouse holds, else from outside
/// the hand: `previous` lands on the last card and every other move on the first. `previous` and
/// `next` walk the hand's shown cards in order and stop at its ends. In two rows `up` and `down`
/// go to the other row's card at the same share of the way along, and stop at the top and bottom
/// rows; in one row they are `previous` and `next`. Nothing moves while a card is lifted over the
/// page or dragged, or while focus is on a day of the week chart, so an arrow there stays put.
/// It returns the place among the hand's children of the card it moved to, `-1`
/// where nothing moved.
///
/// It also marks the card Enter or Space was pressed on (`data-back`), so focus comes back to it
/// once the lift that opened sets down ([`HAND_REFOCUS`]). A press anywhere, or focus reaching a
/// card, clears the mark, so a lift closed by a click leaves focus where the browser does.
const HAND_KEYS_JS: &str = r"if (!window.__zwipeHandKeys) {
  const clear = () => { for (const li of document.querySelectorAll('ul.home-hand > .home-hand-card[data-back]')) delete li.dataset.back; };
  document.addEventListener('keydown', (e) => {
    if ((e.key !== 'Enter' && e.key !== ' ') || !(e.target instanceof Element) || !e.target.matches('ul.home-hand > .home-hand-card > .home-hand-link')) return;
    clear();
    e.target.parentElement.dataset.back = '';
  }, true);
  document.addEventListener('pointerdown', clear, true);
  document.addEventListener('focusin', (e) => {
    if (e.target instanceof Element && e.target.matches('.home-hand-link')) clear();
  });
  const rowOf = (hand, li) => parseFloat(li.style.getPropertyValue(hand.hasAttribute('data-split') ? '--row-split' : '--row-two')) || 0;
  window.__zwipeHandKeys = (step) => {
    const hand = document.querySelector('ul.home-hand');
    if (!hand || document.querySelector('.card-lift') || hand.querySelector(':scope > [data-drag]')) return;
    if (document.activeElement?.closest('.home-week-days')) return -1;
    const list = [...hand.children].filter((li) => li.classList.contains('home-hand-card') && li.querySelector(':scope > .home-hand-link')?.getClientRects().length);
    if (!list.length) return;
    let from = list.findIndex((li) => li.contains(document.activeElement));
    if (from < 0) from = list.indexOf(window.__zwipeHandHover?.li);
    const back = from < 0 ? list.indexOf(window.__zwipeHandLast) : -1;
    if (back >= 0) from = back;
    let to = from;
    if (from < 0) {
      to = step === 'previous' ? list.length - 1 : 0;
    } else if (hand.dataset.rows === '2' && (step === 'up' || step === 'down')) {
      const row = rowOf(hand, list[from]);
      const here = list.filter((li) => rowOf(hand, li) === row);
      const there = list.filter((li) => rowOf(hand, li) === row + (step === 'up' ? -1 : 1));
      if (there.length) {
        const at = here.indexOf(list[from]);
        const k = here.length > 1 ? Math.round(at * (there.length - 1) / (here.length - 1)) : Math.floor((there.length - 1) / 2);
        to = list.indexOf(there[k]);
      }
    } else {
      to = Math.max(0, Math.min(list.length - 1, from + (step === 'previous' || step === 'up' ? -1 : 1)));
    }
    if (to === from && back < 0) return -1;
    list[to].querySelector(':scope > .home-hand-link')?.focus();
    return [...hand.children].indexOf(list[to]);
  };
}";

/// Where focus goes once a card lifted from the hand by Enter or Space sets down: back to that
/// card's link, which holds it again (`HAND_KEYS_JS`). Nothing matches once a press has come
/// since.
pub const HAND_REFOCUS: &str = "ul.home-hand > .home-hand-card[data-back] > .home-hand-link";

/// Lets go of a card a keyboard holds: focus leaves the hand, so [`HOVER_JS`] and [`MOTION_JS`]
/// put the card back. The card is remembered as `window.__zwipeHandLast`, so the next key
/// ([`HAND_KEYS_JS`]) moves on from it rather than from the hand's first card.
const LET_GO_JS: &str = "{ const li = document.activeElement?.closest('ul.home-hand > .home-hand-card'); \
     if (li) { window.__zwipeHandLast = li; document.activeElement.blur(); } }";

/// Sends the place in the hand of the card the card keys act on: the card the pointer or the keys
/// hold, else the one whose link has focus, else the deepest one under the pointer; `-1` for none.
const KEYED_CARD_JS: &str = "const H = window.__zwipeHandHover; const focus = document.activeElement && document.activeElement.closest ? document.activeElement.closest('ul.home-hand > .home-hand-card') : null; const under = document.querySelectorAll('ul.home-hand > .home-hand-card:hover'); const li = (H && H.li && H.li.isConnected ? H.li : null) || focus || (under.length ? under[under.length - 1] : null); dioxus.send(li ? Array.prototype.indexOf.call(li.parentElement.children, li) : -1);";

/// The name [`HAND_KEYS_JS`] reads `key` by.
fn step_name(key: HandKey) -> &'static str {
    match key {
        HandKey::Previous => "previous",
        HandKey::Next => "next",
        HandKey::Up => "up",
        HandKey::Down => "down",
    }
}

/// Waits for the card lift a press opened to appear, sends [`LIFT_UP`], then waits for it to leave
/// the page and sends the place of the card held from then on, or -1 ([`HOVER_JS`]). A lift that has not appeared after 60
/// frames is not waited for. A lift still setting down is the one before: the press lifts its card
/// once that has gone ([`crate::LiftReopen`]), so the wait is for the lift after it. A wait that a
/// later press replaced sends [`LIFT_REPLACED`] and settles nothing.
const LIFT_GONE_JS: &str = "{ const mine = window.__zwipeHandLift = (window.__zwipeHandLift || 0) + 1; \
     let wait = 60, up = false; const look = () => { \
     if (window.__zwipeHandLift !== mine) { dioxus.send(-2); return; } \
     const lift = document.querySelector('.card-lift'); \
     if (lift) { if (!up && !lift.classList.contains('dismissing')) { up = true; dioxus.send(-3); } } \
     else if (up || wait-- <= 0) { dioxus.send(window.__zwipeHandHover?.settle?.() ?? -1); return; } \
     requestAnimationFrame(look); }; look(); }";

/// Answers whether the hand lies in one row, where a mouse holds each card it reaches.
const ONE_ROW_JS: &str = "return document.querySelector('ul.home-hand')?.dataset.rows === '1';";

/// What [`LIFT_GONE_JS`] sends for a wait a later press replaced.
const LIFT_REPLACED: i64 = -2;

/// What [`LIFT_GONE_JS`] sends once the lift it waits for is on the page.
const LIFT_UP: i64 = -3;

/// What a click, a tap, Enter or Space makes of a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Press {
    /// The card is held: out of the hand, with its long label and its button.
    Hold,
    /// The card is inspected, in a card lift over the page.
    Inspect,
}

/// What a press makes of a card that is `held` or resting: a resting card is held, and a held one
/// inspected.
fn after_press(held: bool) -> Press {
    if held { Press::Inspect } else { Press::Hold }
}

/// The card a press holds: its place in the hand and the name of the card dealt there when it was
/// pressed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Pick {
    index: usize,
    name: String,
}

/// The place `pick` names in `hand`, while the hand still deals the picked card there. A hand
/// that is not dealt, or that deals another card at that place, holds no pick.
fn live_pick(hand: &Hand, pick: Option<&Pick>) -> Option<usize> {
    let Hand::Dealt { cards, .. } = hand else {
        return None;
    };
    let pick = pick?;
    let card = cards.get(pick.index)?;
    (card.name == pick.name).then_some(pick.index)
}

/// `length` as the stylesheet reads it: a `calc()` of its rem and its pixels.
fn css_length(length: RemPx) -> String {
    format!("calc({:.3}rem + {:.2}px)", length.rem, length.px)
}

/// The custom properties that place a card at `index` in a hand of `count` whose places' labels
/// hold `label_chars` characters each. In one row: its turn and drop, whether the next card
/// covers it (`--covered`, 1 or 0) and its [`home::LeastStrip`] (`--least-a` of the card's width
/// plus `--least-b`). In two rows: its turn and drop in its own row, the row, whether the next
/// card in the row covers it (`--covered-two`) and so how many label characters its strip must
/// show (`--strip-ch`), how many rows a gathered hand moves it down by (`--gather-rows`) and its
/// turn in the pile (`--pile-turn`). In both, how many characters its label holds (`--label-ch`),
/// which [`ROWS_JS`] holds the drawn words against. How far it moves across, [`ROWS_JS`] measures.
/// A card of a hand that can split ([`TwoRowHand::split`]) also carries its two-row numbers there
/// (`--turn-split`, `--drop-split`, `--row-split`, `--covered-split`, `--strip-ch-split`,
/// `--gather-rows-split`), which the stylesheet draws it by once the hand is split.
fn pose_style(index: usize, count: usize, label_chars: &[usize]) -> String {
    let FanPose { turn_deg, drop_rem } = fan_pose(index, count);
    let least = one_row_strip(index, label_chars);
    let strip = least.unwrap_or_default();
    let two = two_row_place(index, count).unwrap_or_default();
    let covered_two = two.covered();
    let chars = label_chars.get(index).copied().unwrap_or(0);
    let strip_chars = if covered_two { chars } else { 0 };
    let rows_below = gather_rows(index, count).unwrap_or_default();
    let pile_turn = PILE_TURNS.get(index).copied().unwrap_or(0.0);
    let split = TwoRowHand::split(count)
        .map_or_default(|split| {
            let place = split.place(index).unwrap_or_default();
            let strip_chars = if place.covered() { chars } else { 0 };
            format!(
                " --turn-split: {:.2}deg; --drop-split: {:.2}rem; --row-split: {}; --covered-split: {}; --strip-ch-split: {strip_chars}; --gather-rows-split: {};",
                place.pose.turn_deg,
                place.pose.drop_rem,
                place.row,
                u8::from(place.covered()),
                split.gather_rows(index).unwrap_or_default(),
            )
        });
    format!(
        "--turn: {turn_deg:.2}deg; --drop: {drop_rem:.2}rem; --covered: {}; --least-a: {:.4}; --least-b: {}; --turn-two: {:.2}deg; --drop-two: {:.2}rem; --row-two: {}; --covered-two: {}; --strip-ch: {strip_chars}; --gather-rows: {rows_below}; --pile-turn: {pile_turn:.1}deg; --label-ch: {chars};{split}",
        u8::from(least.is_some()),
        strip.per_card,
        css_length(strip.fixed),
        two.pose.turn_deg,
        two.pose.drop_rem,
        two.row,
        u8::from(covered_two),
    )
}

/// The custom properties of a hand of `count` whose places' labels hold `label_chars` characters
/// each. In one row: its outer card's turn and drop, which size the room under the hand; its
/// [`home::OneRowFit`] (`--row-a` card widths plus `--row-b`, over `--row-strips` covered cards,
/// at least one so a lone card divides by something), which sizes its cards and their strips; the
/// widest its cards draw (`--one-row-most`); and how far each card turns past the one before it
/// (`--fan-step`), which a resting label's room counts. In two rows: the top row's right end's
/// turn and drop, the most any card turns and drops, which size the room under the hand and its
/// end corners; how far each card turns past the one before it, which widens what a covered card
/// shows toward its top; how far the second row reaches up over the top one; each row's label
/// room (`a` the top row, `b` the second, zero when there is none), which sizes the cards; how
/// much a gathered card grows (`--gather-scale`) and how much of a card's height the rows leave
/// over it (`--gather-head`); the bounds of a card's width ([`home::two_row_bounds`] as
/// `--two-row-least` and `--two-row-most`, the least also the narrowest a one-row card draws),
/// the share of the hand's width it takes between them, the floor under both
/// (`--two-row-floor`) and how far the hand reaches past its box on each side (`--hand-bleed`).
/// A hand that can split ([`TwoRowHand::split`]) also carries its two-row numbers there, each
/// under its own name ending `-split`, which the stylesheet draws it by once the hand is split.
fn hand_style(count: usize, label_chars: &[usize]) -> String {
    let outer = fan_pose(count.saturating_sub(1), count);
    let fit = one_row_fit(label_chars);
    let top_end = two_row_top(count).saturating_sub(1);
    let outer_two = two_row_place(top_end, count).unwrap_or_default().pose;
    let rows = two_row_labels(label_chars);
    let top = rows.first().copied().unwrap_or_default();
    let bottom = rows.get(1).copied().unwrap_or_default();
    let gather_scale = if rows.len() > 1 {
        GATHER_SCALE
    } else {
        GATHER_SCALE_TOP_ONLY
    };
    let bounds = two_row_bounds(count);
    let split = TwoRowHand::split(count)
        .map_or_default(|split| {
            let end = split
                .place(split.top().saturating_sub(1))
                .unwrap_or_default()
                .pose;
            let rows = split.labels(label_chars);
            let top = rows.first().copied().unwrap_or_default();
            let bottom = rows.get(1).copied().unwrap_or_default();
            format!(
                " --fan-turn-split: {:.2}deg; --fan-drop-split: {:.2}rem; --fan-step-split: {:.2}deg; --strips-a-split: {}; --chars-a-split: {}; --strips-b-split: {}; --chars-b-split: {}; --gather-scale-split: {GATHER_SCALE:.2}; --gather-head-split: {:.2}; --two-row-least-split: {}rem;",
                end.turn_deg,
                end.drop_rem,
                split.turn_step(),
                top.strips,
                top.chars,
                bottom.strips,
                bottom.chars,
                split.gather_head(GATHER_SCALE),
                split.bounds().least_rem,
            )
        });
    format!(
        "--fan-turn: {:.2}deg; --fan-drop: {:.2}rem; --row-a: {:.4}; --row-b: {}; --row-strips: {}; --one-row-most: {ONE_ROW_MOST_REM}rem; --fan-turn-two: {:.2}deg; --fan-drop-two: {:.2}rem; --fan-step-two: {:.2}deg; --tuck-two: {TWO_ROW_TUCK:.2}; --strips-a: {}; --chars-a: {}; --strips-b: {}; --chars-b: {}; --gather-scale: {gather_scale:.2}; --gather-head: {:.2}; --fan-step: {:.2}deg; --two-row-least: {}rem; --two-row-most: {}rem; --two-row-share: {TWO_ROW_SHARE}; --two-row-floor: {TWO_ROW_FLOOR_REM}rem; --hand-bleed: {TWO_ROW_BLEED_REM}rem;{split}",
        outer.turn_deg,
        outer.drop_rem,
        fit.per_card,
        css_length(fit.fixed),
        fit.strips.max(1),
        outer_two.turn_deg,
        outer_two.drop_rem,
        two_row_turn_step(count),
        top.strips,
        top.chars,
        bottom.strips,
        bottom.chars,
        gather_head(count, gather_scale),
        fan_step(count),
        bounds.least_rem,
        bounds.most_rem,
    )
}

/// What [`ROWS_JS`] picks the hand's layout from, as numbers a space apart: the one-row hand's
/// [`home::OneRowFit`] (card widths, then the fixed part's rem and px), the two-row hand's
/// narrowest and widest card in rem ([`home::two_row_bounds`]), the share of its width a card
/// takes between them, how far it reaches past its box on each side in rem, and the resting
/// label's assumed character advance in em and type size in rem. A hand that can split
/// ([`TwoRowHand::split`]) adds what [`ROWS_JS`] splits it by: its single strip's
/// [`home::RowFit`] (card widths, then the fixed part's rem and px), the narrowest a two-row card
/// draws in rem, and the two-row label's type size in rem.
fn fit_data(label_chars: &[usize]) -> String {
    let count = label_chars.len();
    let fit = one_row_fit(label_chars);
    let bounds = two_row_bounds(count);
    let strip = TwoRowHand::split(count)
        .and_then(|_| TwoRowHand::of(count).fits(label_chars).first().copied())
        .map_or_default(|strip| {
            format!(
                " {:.4} {:.3} {:.2} {TWO_ROW_FLOOR_REM} {TWO_ROW_CHIP_FONT_REM}",
                strip.per_card, strip.fixed.rem, strip.fixed.px,
            )
        });
    format!(
        "{:.4} {:.3} {:.2} {} {} {TWO_ROW_SHARE} {TWO_ROW_BLEED_REM} {CHIP_CHAR_EM} {CHIP_FONT_REM}{strip}",
        fit.per_card, fit.fixed.rem, fit.fixed.px, bounds.least_rem, bounds.most_rem,
    )
}

/// The class of the card at `index`, `held` or resting: the hand's card, past what the two-row hand
/// shows when it is, and lifted when held.
fn card_class(index: usize, held: bool) -> String {
    let mut class = String::from("home-hand-card");
    if index >= TWO_ROW_HAND {
        class.push_str(" home-hand-extra");
    }
    if held {
        class.push_str(" lifted");
    }
    class
}

/// The hand for `hand`: its cards fanned, or card shapes while it loads. `href` gives each
/// destination's address for its link, and `on_go` goes there. `on_inspect` takes the card to
/// lift, with [`HandLiftLabel`] and [`HandLiftGo`] about the lift. `on_flavor_expired` fires once
/// when the featured card's countdown reaches zero. With `on_card_key`, the held card (by the
/// pointer or the keys) answers the card keys every card does ([`CardReadKey`]): `i` lifts it as
/// Enter does, and the rest go to `on_card_key` with the card. `faces` holds the face each card
/// shows by Scryfall id, which `v` and a held card's Flip turn; a card missing from it shows its
/// front. Without it each card keeps its own face. `on_step` takes
/// the card a hand key moved to, for a details drawer open over the hand to follow.
#[component]
pub fn HomeHand(
    hand: Hand,
    href: Callback<Destination, String>,
    on_go: EventHandler<Destination>,
    on_inspect: EventHandler<HandCard>,
    on_flavor_expired: EventHandler,
    #[props(default)] on_card_key: Option<EventHandler<(CardReadKey, HandCard)>>,
    #[props(default)] faces: Option<Signal<HashMap<Uuid, usize>>>,
    #[props(default)] on_step: Option<EventHandler<HandCard>>,
) -> Element {
    use_card_tilt();
    use_hook(|| {
        document::eval(DRAG_JS);
        document::eval(AWAY_JS);
        document::eval(HAND_KEYS_JS);
    });
    // The cards dealt, for the card keys to find the held one in.
    let mut dealt: Signal<Vec<HandCard>> = use_signal(Vec::new);
    // Anywhere on the page, since the keys are the hand's alone while it shows, and through the
    // card's details drawer, which follows the card they move to; a field, any other sheet or a
    // dialog keeps them.
    use_scoped_keys_through(
        "body",
        STACK_DETAILS_CLASS,
        &HAND_KEYS,
        Callback::new(move |key: String| {
            let Some(key) = hand_key(&key) else {
                return;
            };
            let step = format!(
                "return window.__zwipeHandKeys?.('{}') ?? -1;",
                step_name(key)
            );
            spawn(async move {
                let Ok(index) = document::eval(&step).join::<i64>().await else {
                    return;
                };
                let moved_to = usize::try_from(index)
                    .ok()
                    .and_then(|index| dealt.peek().get(index).cloned());
                if let (Some(on_step), Some(card)) = (on_step, moved_to) {
                    on_step.call(card);
                }
            });
        }),
    );
    // The card a press holds. It stays lifted and shows its button, and in two rows gathers the
    // hand.
    let mut pick: Signal<Option<Pick>> = use_signal(|| None);
    // The place of the card a mouse or a keyboard holds, in a one-row hand.
    let mut hover: Signal<Option<usize>> = use_signal(|| None);
    use_hook(|| {
        spawn(async move {
            let mut told = document::eval(HOVER_JS);
            while let Ok(index) = told.recv::<i64>().await {
                hover.set(usize::try_from(index).ok());
            }
        });
    });
    // The card a lift over the page shows. The hand holds its pose until the lift has gone, so
    // the card sets down into the gap it left. A card pressed while another's lift is still setting
    // down takes the hand's pose only once its own lift is up.
    let shown: Signal<Option<Pick>> = use_signal(|| None);
    let lift = move |index: usize, card: HandCard| {
        let name = card.name.clone();
        let (mut shown, mut pick, mut hover) = (shown, pick, hover);
        let this = Pick { index, name };
        if shown.peek().is_none() {
            shown.set(Some(this.clone()));
        }
        pick.set(None);
        on_inspect.call(card);
        spawn(async move {
            let mut lift = document::eval(LIFT_GONE_JS);
            let mut held = lift.recv::<i64>().await.unwrap_or(-1);
            if held == LIFT_UP {
                shown.set(Some(this));
                held = lift.recv::<i64>().await.unwrap_or(-1);
            }
            if held == LIFT_REPLACED {
                return;
            }
            hover.set(usize::try_from(held).ok());
            shown.set(None);
        });
    };
    let now_dealt = match &hand {
        Hand::Dealt { cards } => cards.clone(),
        Hand::Loading | Hand::Remembered(_) => Vec::new(),
    };
    use_effect(use_reactive!(|now_dealt| dealt.set(now_dealt)));
    use_page_keys_through(
        STACK_DETAILS_CLASS,
        &CARD_READ_KEYS,
        Callback::new(move |key: String| {
            let pressed = match page_press(&key) {
                PagePress::Card(pressed) => pressed,
                PagePress::Search => {
                    crate::focus_card_search();
                    return;
                }
                PagePress::None => return,
            };
            let Some(on_card_key) = on_card_key else {
                return;
            };
            spawn(async move {
                let Ok(index) = document::eval(KEYED_CARD_JS).recv::<i64>().await else {
                    return;
                };
                let Ok(index) = usize::try_from(index) else {
                    return;
                };
                let Some(card) = dealt.peek().get(index).cloned() else {
                    return;
                };
                match pressed {
                    CardReadKey::Image => lift(index, card),
                    CardReadKey::Printings
                    | CardReadKey::SendTo
                    | CardReadKey::Flip
                    | CardReadKey::Details => on_card_key.call((pressed, card)),
                }
            });
        }),
    );
    let picked = live_pick(&hand, pick.read().as_ref());
    let lifted_at = live_pick(&hand, shown.read().as_ref());
    // A pick whose card the hand no longer deals is dropped, so a card dealt into its place later
    // never comes up held.
    let stale = picked.is_none() && pick.read().is_some();
    use_effect(use_reactive!(|stale| {
        if stale {
            pick.set(None);
        }
    }));
    let count = hand.places();
    if count == 0 {
        return rsx! {};
    }
    let labels = hand.label_chars();
    let Hand::Dealt { cards } = hand else {
        return rsx! {
            div {
                class: "home-hand home-hand-ghost",
                "aria-hidden": "true",
                "data-fit": fit_data(&labels),
                style: hand_style(count, &labels),
                onmounted: move |_| {
                    document::eval(ROWS_JS);
                },
                for index in 0..count {
                    div {
                        key: "{index}",
                        class: "home-hand-card",
                        style: pose_style(index, count, &labels),
                        span { class: "home-hand-face skeleton-bar" }
                        // The label chip each card wears, its words' room held, drawn as a ghost.
                        span { class: "home-hand-labels",
                            span { class: "home-hand-label-row",
                                span { class: "stat-chip home-hand-chip ghost-box",
                                    span { class: "home-hand-chip-short",
                                        {"0".repeat(labels.get(index).copied().unwrap_or_default())}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        };
    };
    let shown_faces = faces.map_or_else(HashMap::new, |faces| faces.read().clone());
    let cards: Vec<HandCard> = cards
        .into_iter()
        .map(|card| on_shown_face(card, &shown_faces))
        .collect();
    let held = lifted_at
        .or(picked)
        .or_else(|| hover().filter(|index| *index < cards.len()));
    rsx! {
        ul {
            class: "home-hand",
            "aria-label": home::HAND,
            "data-fit": fit_data(&labels),
            style: hand_style(count, &labels),
            "data-selected": held.map(|_| "true"),
            onmounted: move |_| {
                document::eval(ROWS_JS);
                document::eval(MOTION_JS);
            },
            onfocusout: move |_| pick.set(None),
            for (index, card) in cards.into_iter().enumerate() {
                HandLink {
                    key: "{index}-{card.name}",
                    class: card_class(index, held == Some(index)),
                    style: pose_style(index, count, &labels),
                    href: href.call(card.destination.clone()),
                    held: held == Some(index),
                    onhold: {
                        let name = card.name.clone();
                        move |()| pick.set(Some(Pick { index, name: name.clone() }))
                    },
                    oninspect: {
                        let card = card.clone();
                        move |()| lift(index, card.clone())
                    },
                    // A card a press holds goes back and keeps focus; one focus holds goes back
                    // as focus leaves the hand.
                    onrelease: move |()| {
                        if pick.peek().is_some() {
                            pick.set(None);
                        } else {
                            document::eval(LET_GO_JS);
                        }
                    },
                    ongo: move |destination: Destination| {
                        pick.set(None);
                        on_go.call(destination);
                    },
                    on_flavor_expired,
                    faces,
                    card,
                }
            }
        }
    }
}

/// `card` drawn on the face `faces` holds for it: that face's image in place of the front's.
fn on_shown_face(mut card: HandCard, faces: &HashMap<Uuid, usize>) -> HandCard {
    let face = faces.get(&card.card.scryfall_data.id).copied().unwrap_or(0);
    if face > 0
        && let Some(url) = card
            .card
            .scryfall_data
            .shown_face_image_url(face, ImageSize::Normal)
    {
        card.image = Some(url.to_owned());
    }
    card
}

/// One card in the hand: a list item holding a link named for what the card is and its card, deck
/// or set, with its image (the card's name in the card's shape when the image fails), and beside
/// the link its label chip holding both wordings (the short one while it rests, the full one
/// while lifted), followed on the featured card by its countdown, which shows beside the full
/// wording while lifted. The chip sits outside the link so it can stack over the next card's
/// face. The item takes the presses, since a resting card is caught by its posed shape on the
/// item rather than by the link. A click or a tap focuses the link and calls what [`after_press`]
/// makes of the card (`onhold` for a resting card, `oninspect` for a `held` one); Enter or Space
/// on the link does the same without moving focus, and Escape anywhere in a held item calls
/// `onrelease` and leaves focus on its link. A finger or a pen focuses the link on the press
/// itself and keeps it focused, and a mouse press moves focus only when it lands on the link. A
/// card whose focus came from a press is marked `data-pressed` until a key is pressed on its link
/// or focus leaves it, and the stylesheet draws the keyboard's focus ring only on a card without
/// the mark. After the chip comes the button the held card shows under it, hidden otherwise:
/// `ongo` is its click, which never reaches the item. A card that turns (another face, or a meld
/// half) draws its image as the shared flippable card image, on the face `faces` keeps for it,
/// and its Flip and Meld follow its button.
/// `on_flavor_expired` fires once when the countdown reaches zero.
#[component]
fn HandLink(
    card: HandCard,
    class: String,
    style: String,
    href: String,
    held: bool,
    onhold: EventHandler,
    oninspect: EventHandler,
    onrelease: EventHandler,
    ongo: EventHandler<Destination>,
    on_flavor_expired: EventHandler,
    faces: Option<Signal<HashMap<Uuid, usize>>>,
) -> Element {
    let sd = card.card.scryfall_data.clone();
    let flip = use_label_flip(&sd, faces);
    let turns = flip.turns() && card.image.is_some();
    let press = move |held: bool| match after_press(held) {
        Press::Hold => onhold.call(()),
        Press::Inspect => oninspect.call(()),
    };
    // Whether the card was held when the pointer came down. A touch can take focus off the hand
    // before its click arrives, which lets the card go, so the click goes by the press, not by
    // the state it finds.
    let mut held_at_press = use_signal(|| false);
    // Whether the pointer that came down was a mouse. A hand in one row holds the card under a
    // mouse except while a lift is setting down, so a mouse's click there always inspects.
    let mut mouse_press = use_signal(|| false);
    let mut failed = use_signal(|| false);
    let mut loaded = use_signal(|| false);
    let mut link: Signal<Option<Rc<MountedData>>> = use_signal(|| None);
    let mut pressed = use_signal(|| false);
    let name = card.accessible_name();
    let destination = card.destination.clone();
    let expires_at = expiry(&card.area);
    rsx! {
        li {
            class,
            style,
            "data-pressed": pressed().then_some("true"),
            onfocusout: move |_| pressed.set(false),
            onpointerdown: move |e: PointerEvent| {
                pressed.set(true);
                held_at_press.set(held);
                mouse_press.set(e.pointer_type() == "mouse");
                if e.pointer_type() != "mouse"
                    && let Some(link) = link()
                {
                    // No mouse events follow the touch, so none of them moves focus off the
                    // link; the click still comes.
                    e.prevent_default();
                    spawn(async move {
                        // A link that cannot take focus still lifts through the tap.
                        let _ = link.set_focus(true).await;
                    });
                }
            },
            // A mouse press on the chips, the button or the resting shape would take focus off the
            // link, and the focusout would lower the card before the click arrives.
            onmousedown: move |e: MouseEvent| e.prevent_default(),
            // Focus moves before the selection does, so the focusout it sends the hand never
            // undoes the new selection.
            onclick: move |_| {
                let link = link();
                let was_held = held || held_at_press.replace(false);
                let by_mouse = mouse_press.replace(false);
                spawn(async move {
                    if let Some(link) = link {
                        let _ = link.set_focus(true).await;
                    }
                    let reached = !was_held
                        && by_mouse
                        && document::eval(ONE_ROW_JS)
                            .join::<bool>()
                            .await
                            .unwrap_or(false);
                    press(was_held || reached);
                });
            },
            onkeydown: move |e: KeyboardEvent| {
                if e.key() != Key::Escape || !held {
                    return;
                }
                let link = link();
                spawn(async move {
                    // An Escape that closes a drawer, sheet or dialog over the hand is that
                    // overlay's, so the card stays held and keeps focus ([`AWAY_JS`] notes it).
                    let closes_overlay = document::eval(ESC_CLOSES_OVERLAY_JS)
                        .join::<bool>()
                        .await
                        .unwrap_or(false);
                    if closes_overlay {
                        return;
                    }
                    if let Some(link) = link {
                        let _ = link.set_focus(true).await;
                    }
                    onrelease.call(());
                });
            },
            a {
                class: "home-hand-link",
                href,
                "aria-label": name,
                draggable: false,
                onmounted: move |e: MountedEvent| link.set(Some(e.data())),
                // A press on the link itself keeps its default and focuses it.
                onmousedown: move |e: MouseEvent| e.stop_propagation(),
                // Handled here rather than through the click Enter would send, so a keyboard
                // moves the card along without taking focus off it.
                onkeydown: move |e: KeyboardEvent| {
                    pressed.set(false);
                    if e.key() != Key::Enter && e.key() != Key::Character(" ".into()) {
                        return;
                    }
                    e.prevent_default();
                    press(held);
                },
                // The item selects; the link only keeps the browser from following it.
                onclick: move |e: MouseEvent| e.prevent_default(),
                span { class: "home-hand-face",
                    if turns {
                        FlippableCardImage {
                            sd,
                            size: ImageSize::Normal,
                            class: "home-hand-image".to_string(),
                            draggable: false,
                            face: Some(flip.face()),
                            on_face_change: flip.on_face_change(),
                            controls: FlipControls::Host,
                        }
                    } else {
                        match card.image.filter(|_| !failed()) {
                            Some(url) => rsx! {
                                img {
                                    class: if loaded() { "home-hand-img shown" } else { "home-hand-img" },
                                    src: url,
                                    alt: "",
                                    draggable: false,
                                    onload: move |_| loaded.set(true),
                                    onerror: move |_| failed.set(true),
                                }
                            },
                            None => rsx! {
                                span { class: "card-proxy home-hand-proxy", "data-proxy-name": "",
                                    span { class: "card-proxy-fit",
                                        span { class: "card-proxy-name", "{card.name}" }
                                    }
                                }
                            },
                        }
                    }
                }
            }
            // One chip holding both wordings, so the lift reads as one chip changing its words.
            span { class: if expires_at.is_some() || card.area.subject().is_some() { "home-hand-labels home-hand-timed" } else { "home-hand-labels" },
                // No box of its own, except as the row above a gathered card in two rows.
                span { class: "home-hand-label-row",
                    span {
                        class: "stat-chip home-hand-chip",
                        "aria-hidden": "true",
                        onmounted: move |_| {
                            document::eval(CHIP_FIT_JS);
                        },
                        span { class: "home-hand-chip-short", {card.area.short_label()} }
                        span { class: "home-hand-chip-full", {card.area.label()} }
                    }
                    // The deck's or the set's name, on a chip of its own beside the label.
                    for subject in card.area.subject() {
                        span { class: "stat-chip home-hand-countdown home-hand-name", "aria-hidden": "true", "{subject}" }
                    }
                    // Keyed by the expiry, so a new featured card counts down afresh.
                    for expires_at in expires_at {
                        Countdown { key: "{expires_at}", expires_at, on_expired: on_flavor_expired }
                    }
                }
            }
            // Beside the link, never in it, and moved with the card as its chip is.
            // Its Flip and Meld follow it on one row, as a featured card's follow its role.
            div { class: "home-hand-go",
                div { class: "home-hand-go-row card-go-row",
                    Button {
                        variant: ButtonVariant::Action,
                        onclick: move |e: MouseEvent| {
                            e.stop_propagation();
                            ongo.call(destination.clone());
                        },
                        {card.area.go_label()}
                    }
                    if turns {
                        {flip.buttons()}
                    }
                }
            }
        }
    }
}

/// When `area`'s card stops being the featured one, for the card that is.
fn expiry(area: &Area) -> Option<DateTime<Utc>> {
    match area {
        Area::Featured(at) => Some(*at),
        Area::LastDeck(_)
        | Area::Suggested
        | Area::Maybeboard
        | Area::NewestSet(_)
        | Area::MostUsed
        | Area::LastAdded => None,
    }
}

/// The chips an inspected hand card wears over its lift: what the card is in its long words, then
/// its deck's or set's name, or the featured card's countdown. `on_flavor_expired` fires once when
/// that countdown reaches zero.
#[component]
pub fn HandLiftLabel(card: HandCard, on_flavor_expired: EventHandler) -> Element {
    rsx! {
        span { class: "stat-chip home-hand-lift-chip", {card.area.label()} }
        for subject in card.area.subject() {
            span { class: "stat-chip home-hand-lift-chip home-hand-lift-name", "{subject}" }
        }
        for expires_at in expiry(&card.area) {
            Countdown {
                key: "{expires_at}",
                class: "stat-chip home-hand-lift-chip home-hand-lift-count",
                expires_at,
                on_expired: on_flavor_expired,
            }
        }
    }
}

/// The button an inspected hand card keeps under its lift, naming where the card goes. `on_go`
/// is its click.
#[component]
pub fn HandLiftGo(card: HandCard, on_go: EventHandler<Destination>) -> Element {
    let destination = card.destination.clone();
    rsx! {
        Button {
            variant: ButtonVariant::Action,
            onclick: move |e: MouseEvent| {
                e.stop_propagation();
                on_go.call(destination.clone());
            },
            {card.area.go_label()}
        }
    }
}

/// The featured card's read-only `Next in mm:ss` chip, drawn as `class`, counting down to `expires_at`
/// once a second. `on_expired` fires once, on the first tick at or past `expires_at`.
#[component]
fn Countdown(
    #[props(default = "stat-chip home-hand-countdown")] class: &'static str,
    expires_at: DateTime<Utc>,
    on_expired: EventHandler,
) -> Element {
    let mut now = use_signal(Utc::now);
    use_future(move || async move {
        let mut expired = false;
        loop {
            sleep_ms(TICK_MS).await;
            let tick = Utc::now();
            now.set(tick);
            if !expired && tick >= expires_at {
                expired = true;
                on_expired.call(());
            }
        }
    });
    rsx! {
        span { class, "{home::NEXT_IN} {countdown(expires_at, now())}" }
    }
}

/// What a key pressed on Home's page does once the hand's own keys have passed on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PagePress {
    /// A card key, for the held card.
    Card(CardReadKey),
    /// `/`: the cursor goes into the card search, since this registration takes the keys from
    /// the search bar's own `/` under it.
    Search,
    /// Nothing on Home.
    None,
}

fn page_press(key: &str) -> PagePress {
    match card_read_key(key) {
        Some(pressed) => PagePress::Card(pressed),
        None if key == CARD_SEARCH_KEY => PagePress::Search,
        None => PagePress::None,
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    fn card(area: Area, destination: Destination) -> HandCard {
        let fixture: zwipe_core::domain::card::Card =
            serde_json::from_str(include_str!("../../zwipe-ui/src/test_support/card.json"))
                .expect("the fixture parses");
        HandCard {
            area,
            name: "Atraxa".to_owned(),
            image: Some("https://cards.scryfall.io/normal/front/a.jpg".to_owned()),
            destination,
            card: fixture,
        }
    }

    fn render(hand: Hand) -> String {
        crate::test_render::render(move || {
            rsx! {
                HomeHand {
                    hand,
                    href: Callback::new(|d: Destination| format!("{d:?}")),
                    on_go: move |_| {},
                    on_inspect: move |_| {},
                    on_flavor_expired: move |()| {},
                }
            }
        })
    }

    #[test]
    fn a_card_turned_to_its_back_shows_the_back_s_image() {
        let mut hand_card = card(Area::Suggested, Destination::Commanders);
        let mut data = serde_json::to_value(&hand_card.card).expect("the card serializes");
        let sd = data.get_mut("scryfall_data").expect("its data");
        let front = sd["image_uris"].clone();
        let mut back = front.clone();
        back["normal"] = serde_json::json!("https://cards.scryfall.io/normal/back/b.jpg");
        sd["image_uris"] = serde_json::Value::Null;
        sd["layout"] = serde_json::json!("transform");
        sd["card_faces"] = serde_json::json!([
            { "object": "card_face", "name": "Delver of Secrets", "mana_cost": "{U}",
              "type_line": "Creature", "oracle_text": "", "image_uris": front },
            { "object": "card_face", "name": "Insectile Aberration", "mana_cost": "",
              "type_line": "Creature", "oracle_text": "", "image_uris": back }
        ]);
        hand_card.card = serde_json::from_value(data).expect("the two-faced card parses");
        let id = hand_card.card.scryfall_data.id;

        let turned = on_shown_face(hand_card.clone(), &HashMap::from([(id, 1)]));
        assert_eq!(
            turned.image.as_deref(),
            Some("https://cards.scryfall.io/normal/back/b.jpg")
        );
        let front = on_shown_face(hand_card.clone(), &HashMap::new());
        assert_eq!(
            front.image, hand_card.image,
            "a card not turned keeps its front"
        );
    }

    #[test]
    fn each_card_is_a_named_link_with_its_area_chip() {
        let html = render(Hand::Dealt {
            cards: vec![
                card(Area::Suggested, Destination::Commanders),
                card(
                    Area::LastDeck("Elves".to_owned()),
                    Destination::Deck(Uuid::nil()),
                ),
            ],
        });
        assert!(
            html.contains(r#"aria-label="Suggested commander: Atraxa""#),
            "{html}"
        );
        assert!(
            html.contains(r#"aria-label="Last deck modified: Elves""#),
            "{html}"
        );
        assert!(html.contains(r#"href="Commanders""#), "{html}");
        assert!(
            html.contains(
                r#"<span class="home-hand-chip-short">Commanders</span><span class="home-hand-chip-full">Suggested commander</span>"#
            ),
            "{html}"
        );
        assert!(
            html.contains(
                r#"<span class="home-hand-chip-short">Deck</span><span class="home-hand-chip-full">Last deck modified</span></span><span class="stat-chip home-hand-countdown home-hand-name" aria-hidden="true">Elves</span>"#
            ),
            "{html}"
        );
        assert_eq!(
            html.matches(r#"class="stat-chip home-hand-chip""#).count(),
            2,
            "one chip per card: {html}"
        );
        assert_eq!(html.matches("<a ").count(), 2, "{html}");
        assert_eq!(html.matches("<li ").count(), 2, "{html}");
        let link_end = html.find("</a>").expect("a card's link closes");
        let labels = html.find("home-hand-labels").expect("a card has its chip");
        assert!(
            link_end < labels,
            "the chip sits beside the link, outside it: {html}"
        );
    }

    #[test]
    fn each_card_and_the_hand_carry_the_numbers_their_room_is_sized_by() {
        let cards = (0..7)
            .map(|_| card(Area::Suggested, Destination::Commanders))
            .collect();
        let html = render(Hand::Dealt { cards });
        assert!(
            html.contains(
                "--fan-turn: 12.00deg; --fan-drop: 2.00rem; --row-a: 1.1544; --row-b: calc(33.324rem + 12.42px); --row-strips: 6; --one-row-most: 15rem; --fan-turn-two: 8.40deg; --fan-drop-two: 0.43rem; --fan-step-two: 5.60deg; --tuck-two: 0.40; --strips-a: 3; --chars-a: 30; --strips-b: 2; --chars-b: 20; --gather-scale: 1.30; --gather-head: 0.30; --fan-step: 4.00deg; --two-row-least: 7rem; --two-row-most: 10rem; --two-row-share: 0.24; --two-row-floor: 5.5rem; --hand-bleed: 1rem;"
            ),
            "{html}"
        );
        assert!(
            html.contains(
                "--turn: -12.00deg; --drop: 2.00rem; --covered: 1; --least-a: -0.0672; --least-b: calc(5.554rem + 2.07px); --turn-two: -8.40deg; --drop-two: 0.43rem; --row-two: 0; --covered-two: 1; --strip-ch: 10;"
            ),
            "{html}"
        );
        assert!(
            html.contains(
                "--turn-two: 8.40deg; --drop-two: 0.43rem; --row-two: 0; --covered-two: 0; --strip-ch: 0;"
            ),
            "the top row's last card shows whole: {html}"
        );
        assert!(
            html.contains(
                "--turn-two: -5.60deg; --drop-two: 0.19rem; --row-two: 1; --covered-two: 1; --strip-ch: 10;"
            ),
            "the fifth card starts the second row: {html}"
        );
        assert_eq!(
            html.matches("--covered: 1;").count(),
            6,
            "every card but the last shows a strip in one row: {html}"
        );
        assert!(
            html.contains(r#"data-fit="1.1544 33.324 12.42 7 10 0.24 1 0.6 0.75""#),
            "the hand carries what its layout is picked from: {html}"
        );
        assert_eq!(
            html.matches("--label-ch: 10;").count(),
            7,
            "every card says how long its label is: {html}"
        );
        assert!(
            !html.contains("data-rows"),
            "the hand's script picks the layout: {html}"
        );
        assert!(!html.contains("--step"), "{html}");
    }

    #[test]
    fn a_hand_of_four_carries_its_split_beside_its_single_strip() {
        let cards = (0..4)
            .map(|_| card(Area::Suggested, Destination::Commanders))
            .collect();
        let html = render(Hand::Dealt { cards });
        assert!(
            html.contains(
                "--strips-a: 3; --chars-a: 30; --strips-b: 0; --chars-b: 0; --gather-scale: 1.00; --gather-head: 0.00;"
            ),
            "the hand's own numbers are the single strip's: {html}"
        );
        assert!(
            html.contains(
                " --fan-turn-split: 2.80deg; --fan-drop-split: 0.05rem; --fan-step-split: 5.60deg; --strips-a-split: 1; --chars-a-split: 10; --strips-b-split: 1; --chars-b-split: 10; --gather-scale-split: 1.30; --gather-head-split: 0.30; --two-row-least-split: 7rem;"
            ),
            "{html}"
        );
        assert!(
            html.contains(
                "--label-ch: 10; --turn-split: -2.80deg; --drop-split: 0.05rem; --row-split: 0; --covered-split: 1; --strip-ch-split: 10; --gather-rows-split: 1;"
            ),
            "the first card starts the split's top row: {html}"
        );
        assert!(
            html.contains(
                "--turn-split: 2.80deg; --drop-split: 0.05rem; --row-split: 1; --covered-split: 0; --strip-ch-split: 0; --gather-rows-split: 0;"
            ),
            "the last card ends its second row: {html}"
        );
        assert!(
            html.contains(r#"0.24 1 0.6 0.75 0.9885 14.766 16.29 5.5 0.6875""#),
            "the hand carries what its split is picked from: {html}"
        );
        assert!(
            !html.contains("data-split"),
            "the hand's script splits it: {html}"
        );
    }

    #[test]
    fn a_hand_of_five_carries_no_split() {
        let cards = (0..5)
            .map(|_| card(Area::Suggested, Destination::Commanders))
            .collect();
        let html = render(Hand::Dealt { cards });
        assert!(!html.contains("-split"), "{html}");
        assert!(html.contains(r#"0.24 1 0.6 0.75""#), "{html}");
    }

    #[test]
    fn the_most_used_and_last_added_cards_wear_both_wordings_and_no_countdown() {
        let html = render(Hand::Dealt {
            cards: vec![
                card(Area::MostUsed, Destination::Playstyle),
                card(Area::LastAdded, Destination::Deck(Uuid::nil())),
            ],
        });
        for words in [
            home::MOST_USED_SHORT,
            home::MOST_USED,
            home::LAST_ADDED_SHORT,
            home::LAST_ADDED,
            "aria-label=\"Your most used card: Atraxa\"",
            "aria-label=\"Last card added: Atraxa\"",
        ] {
            assert!(html.contains(words), "{words}: {html}");
        }
        assert!(!html.contains("home-hand-timed"), "{html}");
    }

    #[test]
    fn the_featured_card_carries_its_countdown_beside_its_chip() {
        let html = render(Hand::Dealt {
            cards: vec![card(Area::Featured(Utc::now()), Destination::Commanders)],
        });
        assert!(html.contains("00:00"), "{html}");
        let labels = html
            .find(r#"class="home-hand-labels home-hand-timed""#)
            .expect("the featured card's labels make room for its countdown");
        let chip = html
            .find("home-hand-chip-full")
            .expect("a card has its chip");
        let countdown = html
            .find("home-hand-countdown")
            .expect("the featured card counts down");
        assert!(
            labels < chip && chip < countdown,
            "the countdown follows the chip in its layer: {html}"
        );
        assert!(
            html.find("</a>").expect("a card's link closes") < countdown,
            "the countdown sits outside the link: {html}"
        );
    }

    #[test]
    fn only_the_featured_card_makes_room_for_a_countdown() {
        let html = render(Hand::Dealt {
            cards: vec![card(Area::Suggested, Destination::Commanders)],
        });
        assert!(html.contains(r#"class="home-hand-labels""#), "{html}");
        assert!(!html.contains("home-hand-timed"), "{html}");
        assert!(!html.contains("home-hand-countdown"), "{html}");
    }

    #[test]
    fn the_loading_hand_is_card_shapes_with_no_words() {
        let html = render(Hand::Loading);
        assert!(html.contains(r#"aria-hidden="true""#), "{html}");
        assert_eq!(
            html.matches("home-hand-face skeleton-bar").count(),
            home::LOADING_PLACES,
            "{html}"
        );
        assert!(
            html.contains("--strips-a: 3; --chars-a: 24; --strips-b: 2; --chars-b: 11;"),
            "the ghost makes the room a full hand's labels take: {html}"
        );
        assert!(
            html.contains(r#"data-fit="1.1544 26.124 12.42 7 10 0.24 1 0.6 0.75""#),
            "the ghost picks its layout as a full hand does: {html}"
        );
        assert!(!html.contains("<a "), "{html}");
        assert_eq!(
            html.matches("stat-chip home-hand-chip ghost-box").count(),
            home::LOADING_PLACES,
            "each card's label chip ghosts, its words unseen: {html}"
        );
    }

    #[test]
    fn a_remembered_hand_ghosts_as_its_own_places() {
        let html = render(Hand::Remembered(vec![8, 3, 10]));
        assert_eq!(
            html.matches("home-hand-face skeleton-bar").count(),
            3,
            "{html}"
        );
        assert!(
            html.contains("--strips-a: 2; --chars-a: 11; --strips-b: 0; --chars-b: 0;"),
            "the ghost makes the room the remembered labels take: {html}"
        );
        assert_eq!(
            html.matches("stat-chip home-hand-chip ghost-box").count(),
            3,
            "{html}"
        );
        assert!(!render(Hand::Remembered(Vec::new())).contains("home-hand"));
    }

    #[test]
    fn a_resting_hand_is_unmarked() {
        let html = render(Hand::Dealt {
            cards: vec![card(Area::Suggested, Destination::Commanders)],
        });
        assert!(
            !html.contains("data-selected"),
            "a hand with nothing held rests: {html}"
        );
    }

    /// The layout [`ROWS_JS`] picks from a hand's `data-fit` for `room_px` of width at a root
    /// font size of `font_px`, by the script's own sum, with every label as wide as assumed.
    fn picked(fit: &str, room_px: f64, font_px: f64) -> home::Rows {
        let numbers: Vec<f64> = fit
            .split(' ')
            .map(|number| number.parse().expect("a number"))
            .collect();
        let [
            per_card,
            fixed_rem,
            fixed_px,
            least,
            most,
            share,
            bleed,
            _,
            _,
            strip @ ..,
        ] = &numbers[..]
        else {
            panic!("nine numbers or more: {fit}");
        };
        let wide = room_px + 2.0 * bleed * font_px;
        let card = (room_px - fixed_rem * font_px - fixed_px) / per_card;
        let aim = (share * wide).clamp(least * font_px, most * font_px);
        if card >= aim {
            return home::Rows::One;
        }
        match strip {
            [strip_per, strip_rem, strip_px, floor, _]
                if (wide - strip_rem * font_px - strip_px) / strip_per < floor * font_px =>
            {
                home::Rows::Split
            }
            [] | [_, _, _, _, _] => home::Rows::Two,
            _ => panic!("nine numbers or fourteen: {fit}"),
        }
    }

    #[test]
    fn the_hands_layout_follows_its_parents_width_and_its_labels_not_the_window() {
        let hands: [&[usize]; 8] = [
            &[4, 10, 10, 9, 8, 3, 10],
            &[10, 10, 8, 3],
            &[4, 10, 8, 3],
            &[10, 10, 8, 10],
            &[10, 8, 3],
            &[8, 3, 10],
            &[8, 3],
            &[4],
        ];
        let mut picks = Vec::new();
        for labels in hands {
            let fit = fit_data(labels);
            for room in (260..=1400_u32).step_by(7).map(f64::from) {
                for root in [16.0, 20.0] {
                    let pick = picked(&fit, room, root);
                    assert_eq!(
                        pick,
                        home::rows(labels, room, root),
                        "{labels:?} in {room}px at a {root}px root"
                    );
                    picks.push(pick);
                }
            }
        }
        assert!(
            picks.contains(&home::Rows::Split),
            "a narrow hand of four long labels splits"
        );
        assert!(
            ROWS_JS.contains("toggleAttribute('data-split', split)"),
            "{ROWS_JS}"
        );
        assert!(ROWS_JS.contains("hand.dataset.fit"), "{ROWS_JS}");
        assert!(!ROWS_JS.contains("innerWidth"), "{ROWS_JS}");
    }

    #[test]
    fn a_hand_with_no_card_draws_nothing() {
        let html = render(Hand::Dealt { cards: Vec::new() });
        assert!(!html.contains("home-hand"), "{html}");
    }

    #[test]
    fn a_resting_card_is_not_marked_as_pressed() {
        let html = render(Hand::Dealt {
            cards: vec![card(Area::Suggested, Destination::Commanders)],
        });
        assert!(!html.contains("data-pressed"), "{html}");
    }

    #[test]
    fn a_press_holds_a_resting_card_and_inspects_a_held_one() {
        assert_eq!(after_press(/* held */ false), Press::Hold);
        assert_eq!(after_press(/* held */ true), Press::Inspect);
    }

    #[test]
    fn an_inspected_card_wears_its_long_label_and_keeps_its_button() {
        let deck = card(
            Area::LastDeck("Elves".to_owned()),
            Destination::Deck(Uuid::nil()),
        );
        let html = crate::test_render::render(move || {
            rsx! {
                HandLiftLabel { card: deck.clone(), on_flavor_expired: move |()| {} }
                HandLiftGo { card: deck, on_go: move |_| {} }
            }
        });
        assert!(html.contains(home::LAST_DECK), "{html}");
        assert!(html.contains("home-hand-lift-name\">Elves<"), "{html}");
        assert!(html.contains("<button"), "{html}");
    }

    #[test]
    fn each_card_holds_its_button_beside_its_link() {
        let html = render(Hand::Dealt {
            cards: vec![card(Area::MostUsed, Destination::Playstyle)],
        });
        let button = html
            .find(home::GO_PLAYSTYLE)
            .expect("the card holds its button");
        assert!(
            html.find("</a>").expect("a card's link closes") < button,
            "the button sits outside the link: {html}"
        );
        assert!(
            button < html.find("</li>").expect("a card's item closes"),
            "{html}"
        );
        assert!(html.contains(r#"class="home-hand-go""#), "{html}");
    }

    #[test]
    fn a_hand_longer_than_two_rows_hold_marks_the_rest_to_hide_in_two_rows() {
        let cards = (0..=TWO_ROW_HAND)
            .map(|_| card(Area::Suggested, Destination::Commanders))
            .collect();
        let html = render(Hand::Dealt { cards });
        assert_eq!(html.matches("home-hand-extra").count(), 1, "{html}");
        assert!(
            html.contains("--strips-a: 3; --chars-a: 30; --strips-b: 3; --chars-b: 30;"),
            "the hidden card makes no room: {html}"
        );
    }

    /// Home's hand takes the page keys, so it hands `/` to the card search, as every screen with
    /// a search bar does, and still keeps the card keys.
    #[test]
    fn slash_on_home_goes_to_the_card_search() {
        assert_eq!(page_press(CARD_SEARCH_KEY), PagePress::Search);
        assert_eq!(page_press("/"), PagePress::Search);
        assert_eq!(page_press("p"), PagePress::Card(CardReadKey::Printings));
        assert_eq!(page_press("x"), PagePress::None);
    }

    #[test]
    fn a_new_hand_takes_the_last_ones_layout_before_anything_is_measured() {
        let at = |part: &str| {
            assert_eq!(ROWS_JS.matches(part).count(), 1, "{part}");
            ROWS_JS.find(part)
        };
        let place = at("const place = (hand) =>");
        let rows = at("hand.dataset.rows = before.rows;");
        let split = at("hand.toggleAttribute('data-split', before.split);");
        let measured = at("getComputedStyle(document.documentElement)");
        assert!(place < rows && rows < split && split < measured);
        assert!(measured < at("box.clientWidth"));
        assert!(measured < at("stood.set(box, { rows, split });"));
    }

    #[test]
    fn nothing_in_the_hand_anchors_the_page_s_scroll() {
        let css = include_str!("../assets/magic.css");
        let rule = css.split("\n.home-hand {").nth(1).expect("the hand's rule");
        let rule = rule.split('}').next().expect("its end");
        assert!(rule.contains("overflow-anchor: none;"), "{rule}");
    }
}
