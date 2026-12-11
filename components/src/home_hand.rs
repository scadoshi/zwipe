//! Home's hand: real cards fanned in an arc across the page, one per area, each a link into it. On
//! a phone the cards stand in two rows instead, the first four over the rest, each row a fan of its
//! own and the second reaching up over the top row's lower part.
//!
//! Each card wears a small label chip naming its area, straddling the card's top edge at its left,
//! drawn over the neighboring cards so its words always show. Under a mouse or keyboard focus a
//! card eases out of the hand and straightens, and its chip travels to center above it and says
//! what the card is ("Last deck modified", "Featured card"). Under a mouse the lifted card leans
//! toward the pointer with the deck page's card tilt and its shine.
//!
//! A click, a tap, Enter or Space selects a card, the same at every width: it stays lifted with
//! its chips shown and a button under it naming where it goes ("Open deck"), the only way from a
//! card to its page. Escape or a press anywhere else puts it back ([`AWAY_JS`]). On a phone a
//! selected card also gathers the hand: it slides to the middle of the hand's lowest row, upright
//! and a little larger, over a pile of the other cards, with its long label and the name or
//! countdown centered above it.
//!
//! Selecting the selected card again inspects it: it travels to the middle of the window, upright
//! and as large as fits, over a veil that blurs and dims the page, with its chips above it and its
//! button under it ([`INSPECT_JS`]). The card again, the veil or Escape sends it back to where it
//! was selected, still selected.
//!
//! A mouse can also pick a card up and drag it about the window, and let go it springs back into
//! its slot without selecting it ([`DRAG_JS`]). A hand of more than [`NARROW_HAND`] cards shows
//! only its first [`NARROW_HAND`] on a phone. A user with no deck finds a card back at the hand's
//! end holding Create deck, which never selects. The look is the `.home-hand*` rules in
//! `magic.css`.

use std::rc::Rc;

use chrono::{DateTime, Utc};
use dioxus::prelude::*;
use orangui::{Button, ButtonVariant};
use zwipe_ui::screens::home::{
    self, Area, Destination, FanPose, Hand, HandCard, NARROW_HAND, NARROW_ROW, NARROW_ROW_TUCK,
    countdown, fan_pose, narrow_offset, narrow_place, narrow_rows, narrow_turn_step,
};

use crate::card_lift::standard_back_url;
use crate::card_tilt::use_card_tilt;
use crate::sleep::sleep_ms;

/// How often the featured card's countdown ticks, in milliseconds.
const TICK_MS: u32 = 1000;

/// How much a phone's gathered card grows, in a hand of two rows. Its bottom stays on the lowest
/// row's, so it reaches 1.3 cards up into the 1.6 cards of height the two rows take (the second
/// row tucks 0.4 of a card under the first), which leaves the room above it, with the hand's top
/// padding, for a label chip of two lines at 0.75rem on a 320px screen.
const GATHER_SCALE: f64 = 1.3;

/// How much a phone's gathered card grows in a hand of one row: not at all, since one row leaves
/// no height to grow into.
const GATHER_SCALE_ONE_ROW: f64 = 1.0;

/// How far each card in a phone's gathered pile turns about its bottom, in degrees, by its place in
/// the hand, so their top corners fan out from behind the card on top as a loose stack does.
const PILE_TURNS: [f64; NARROW_HAND] = [-2.0, 1.5, -1.0, 2.5, -1.5, 1.0, -2.5, 2.0];

/// Sizes each label chip to its words, installed once per page as `window.__zwipeHandChips` and
/// run again for each chip that mounts.
///
/// A chip draws both its wordings on top of each other, so its own size is set rather than
/// taken from its words: each wording's box goes on the chip's layer as `--short-w`, `--short-h`,
/// `--full-w` and `--full-h` (layout pixels, untouched by the lift's scale), with the chip's
/// padding and border as `--chip-edge-x` and `--chip-edge-y`, and kept up to date as fonts load
/// or the card resizes. Lifting a card then eases the chip from one size to the other. The
/// featured card's countdown sits beside its chip in the same layer, so its width goes there too,
/// as `--count-w`, to center the two as a pair (on a phone, to keep the stacked pair on the
/// screen). The clear room beside the widest row of cards goes on the hand as `--hand-free`, which
/// lets an end card keep its chips centered.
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
  const room = (hand) => {
    const lefts = [...hand.children].map((li) => li.getBoundingClientRect()).filter((r) => r.width > 0).map((r) => r.left);
    const free = lefts.length ? Math.min(...lefts) - hand.getBoundingClientRect().left : 0;
    hand.style.setProperty('--hand-free', Math.max(0, Math.floor(free) - 8) + 'px');
  };
  const hands = new ResizeObserver((entries) => { for (const e of entries) room(e.target); });
  window.__zwipeHandChips = () => {
    for (const hand of document.querySelectorAll('ul.home-hand')) {
      if (!seen.has(hand)) { seen.add(hand); hands.observe(hand); }
      room(hand);
    }
    for (const t of document.querySelectorAll('.home-hand-chip-short, .home-hand-chip-full, .home-hand-countdown')) {
      if (!seen.has(t)) { seen.add(t); ro.observe(t); }
    }
  };
}
window.__zwipeHandChips();";

/// Lets a mouse grab a hand card and drag it about the window, installed once per page.
///
/// Pressing a linked card and moving past `START` px picks it up: the card goes on a fixed box
/// over its slot (`--drag-left`, `--drag-top`, `--drag-width`) marked `data-drag="held"`, and
/// follows the pointer as `--drag-x` and `--drag-y`, held at the point it was grabbed
/// (`--grab-x`, `--grab-y`, from the card's bottom center), leaning with the pointer's sideways
/// speed as `--drag-lean`, at most `MOST` degrees. Letting go, Escape, a cancel, leaving the
/// window or the window losing focus sends it home: `data-drag="back"` while it springs back for
/// `BACK` ms, then into the hand again. The click a drag ends in is eaten, so it never goes; a
/// press without the move is a plain click. Touch, pen, other buttons, modifier keys, the
/// first-deck card back, a selected card's button, an inspected card and `prefers-reduced-motion`
/// never drag.
/// magic.css draws it.
const DRAG_JS: &str = r"if (!window.__zwipeHandDrag) {
  window.__zwipeHandDrag = true;
  const START = 6, MOST = 8, BACK = 440, ROOT = document.documentElement;
  const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
  let d = null, eat = false, flying = 0;
  const hold = (e) => e.preventDefault();
  const frame = () => {
    d.raf = 0;
    d.v *= 0.8;
    d.lean += (Math.max(-MOST, Math.min(MOST, d.v * 6)) - d.lean) * 0.25;
    const s = d.link.style;
    s.setProperty('--drag-x', d.x - d.x0 + 'px');
    s.setProperty('--drag-y', d.y - d.y0 + 'px');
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
  const home = () => {
    if (!d) return;
    const { li, link, hand, id, held, raf } = d;
    d = null;
    if (!held) return;
    eat = true;
    flying++;
    cancelAnimationFrame(raf);
    try { hand.releasePointerCapture(id); } catch {}
    ROOT.classList.remove('home-hand-dragging');
    li.dataset.drag = 'back';
    for (const v of ['--drag-x', '--drag-y', '--drag-lean']) link.style.removeProperty(v);
    setTimeout(() => {
      flying--;
      if (!flying && !d?.held) removeEventListener('wheel', hold);
      delete li.dataset.drag;
      for (const v of ['--drag-left', '--drag-top', '--drag-width', '--grab-x', '--grab-y']) link.style.removeProperty(v);
    }, BACK);
  };
  document.addEventListener('pointerdown', (e) => {
    eat = false;
    if (d || e.pointerType !== 'mouse' || e.button !== 0 || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey || still()) return;
    if (e.target instanceof Element && e.target.closest('.home-hand-go')) return;
    const li = e.target instanceof Element ? e.target.closest('.home-hand-card') : null;
    const link = li?.querySelector(':scope > .home-hand-link');
    if (!link || li.dataset.drag || li.dataset.inspect) return;
    d = { li, link, hand: li.parentElement, id: e.pointerId, x0: e.clientX, y0: e.clientY, x: e.clientX, y: e.clientY, t: e.timeStamp, v: 0, lean: 0, held: false, raf: 0 };
  });
  document.addEventListener('pointermove', (e) => {
    if (!d || e.pointerId !== d.id) return;
    if (!d.held) {
      if (Math.hypot(e.clientX - d.x0, e.clientY - d.y0) <= START) return;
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

/// Puts the selected card back when a press lands anywhere but its card, installed once per
/// page. The card's button sits in the card's list item, so a press on it is not one. The press
/// lowers the card the way leaving its focus does: it blurs the card's link, or, when the link
/// never took focus, sends the hand the focusout itself. The press then goes on to whatever it
/// landed on. While a card is inspected, or on its way back, the veil takes the press instead.
///
/// Focus moving between a card's link and its button never leaves the card, so that focusout is
/// stopped on its way down and the hand, which lowers a card on any focusout it hears, never
/// hears it.
const AWAY_JS: &str = r"if (!window.__zwipeHandAway) {
  window.__zwipeHandAway = true;
  document.addEventListener('pointerdown', (e) => {
    const card = document.querySelector('ul.home-hand[data-selected]:not([data-inspect]) > .lifted');
    if (!card || card.contains(e.target)) return;
    if (card.contains(document.activeElement)) document.activeElement.blur();
    else card.dispatchEvent(new FocusEvent('focusout', { bubbles: true }));
  }, true);
  document.addEventListener('focusout', (e) => {
    const card = e.target instanceof Element ? e.target.closest('.home-hand-card') : null;
    if (card && e.relatedTarget instanceof Node && card.contains(e.relatedTarget)) e.stopPropagation();
  }, true);
}";

/// Inspects a selected card, installed once per page as `window.__zwipeHandInspect` and called
/// with the inspected card's index, or -1 when none is.
///
/// The hand is marked `data-inspect="open"` first, which locks the page's scroll, so the card's
/// slot is measured where it rests while locked. The card's list item then takes the slot's box
/// (`--slot-left`, `--slot-top`, `--slot-width`), which its link goes fixed on, and how far the
/// link moves and grows about its bottom center (`--inspect-x`, `--inspect-y`, `--inspect-scale`)
/// to stand centered in the window: as tall as the window less `LABEL_REM` of room for its chips
/// above, `GO_REM` for its button below and `MARGIN` px at each edge, at most `MOST_VH` of the
/// window's height and no wider than the window less its edges. A short window shrinks the card
/// under its own size, so its chips and its button stay inside the window. The card's top and
/// bottom (`--inspect-top`, `--inspect-bottom`) place the chips and the button, and the item is
/// marked `data-inspect="open"`. Sent back, the item and the hand are marked
/// `data-inspect="back"` for `BACK` ms while the card eases home, then lose the mark; under
/// `prefers-reduced-motion` at once. A hand whose marked item is gone, replaced while it was
/// inspected, loses its own mark on the next call, so the veil and the scroll lock never outlive
/// the card. A resize places an open card again. Tab and Shift+Tab move only between the inspected
/// card and its button. magic.css draws it and the veil behind it.
const INSPECT_JS: &str = r"if (!window.__zwipeHandInspect) {
  const BACK = 320, MARGIN = 16, LABEL_REM = 4.5, GO_REM = 3.5, MOST_VH = 0.7;
  const VARS = ['--slot-left', '--slot-top', '--slot-width', '--inspect-x', '--inspect-y', '--inspect-scale', '--inspect-top', '--inspect-bottom'];
  const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
  let timer = 0;
  const place = (li) => {
    const r = li.getBoundingClientRect();
    if (!r.width) return false;
    const rem = parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
    const vw = document.documentElement.clientWidth, vh = innerHeight;
    const fit = Math.min(vh - 2 * MARGIN - (LABEL_REM + GO_REM) * rem, vh * MOST_VH, (vw - 2 * MARGIN) * 680 / 488);
    const h = Math.max(1, fit), top = Math.max(MARGIN + LABEL_REM * rem, (vh - h) / 2);
    const s = li.style;
    s.setProperty('--slot-left', r.left + 'px');
    s.setProperty('--slot-top', r.top + 'px');
    s.setProperty('--slot-width', r.width + 'px');
    s.setProperty('--inspect-x', vw / 2 - (r.left + r.width / 2) + 'px');
    s.setProperty('--inspect-y', top + h - r.bottom + 'px');
    s.setProperty('--inspect-scale', String(h / r.height));
    s.setProperty('--inspect-top', top + 'px');
    s.setProperty('--inspect-bottom', top + h + 'px');
    return true;
  };
  const end = (hand) => {
    for (const li of hand.querySelectorAll(':scope > [data-inspect]')) {
      delete li.dataset.inspect;
      for (const v of VARS) li.style.removeProperty(v);
    }
    delete hand.dataset.inspect;
  };
  const raise = (hand, li) => {
    clearTimeout(timer);
    hand.dataset.inspect = 'open';
    if (!place(li)) { end(hand); return; }
    li.dataset.inspect = 'open';
  };
  const lower = (hand, li) => {
    clearTimeout(timer);
    li.dataset.inspect = 'back';
    hand.dataset.inspect = 'back';
    timer = setTimeout(() => end(hand), still() ? 0 : BACK);
  };
  window.__zwipeHandInspect = (index) => requestAnimationFrame(() => {
    const hand = document.querySelector('ul.home-hand');
    if (!hand) return;
    const li = index >= 0 ? hand.children[index] : null;
    const open = hand.querySelector(':scope > [data-inspect=open]');
    if (open && open !== li) lower(hand, open);
    if (li && li.dataset.inspect !== 'open') raise(hand, li);
    if (hand.dataset.inspect && !hand.querySelector(':scope > [data-inspect]')) {
      clearTimeout(timer);
      end(hand);
    }
  });
  addEventListener('resize', () => {
    const li = document.querySelector('ul.home-hand > [data-inspect=open]');
    if (li) place(li);
  });
  document.addEventListener('keydown', (e) => {
    const li = e.key === 'Tab' ? document.querySelector('ul.home-hand > [data-inspect=open]') : null;
    if (!li) return;
    const stops = [li.querySelector(':scope > .home-hand-link'), li.querySelector(':scope > .home-hand-go > .btn-action')].filter(Boolean);
    const at = stops.indexOf(document.activeElement);
    e.preventDefault();
    stops[(at + (e.shiftKey ? stops.length - 1 : 1)) % stops.length]?.focus();
  }, true);
}";

/// How a picked card is held: selected, with its chips and its button in the hand, or inspected,
/// in the middle of the window over a veil.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    Selected,
    Inspected,
}

/// What a click, a tap, Enter or Space makes of a card held as `held`: a resting card is selected,
/// a selected one inspected, and an inspected one goes back to selected.
fn after_press(held: Option<Held>) -> Held {
    match held {
        None | Some(Held::Inspected) => Held::Selected,
        Some(Held::Selected) => Held::Inspected,
    }
}

/// What Escape makes of a card held as `held`: an inspected card goes back to selected and a
/// selected one back into the hand.
fn after_escape(held: Option<Held>) -> Option<Held> {
    match held {
        Some(Held::Inspected) => Some(Held::Selected),
        Some(Held::Selected) | None => None,
    }
}

/// The picked card: its place in the hand, the name of the card dealt there when it was picked,
/// and how it is held.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Pick {
    index: usize,
    name: String,
    held: Held,
}

/// The place `pick` names in `hand` and how its card is held, while the hand still deals the
/// picked card there. A hand that is not dealt, or that deals another card at that place, holds
/// no pick.
fn live_pick(hand: &Hand, pick: Option<&Pick>) -> Option<(usize, Held)> {
    let Hand::Dealt { cards, .. } = hand else {
        return None;
    };
    let pick = pick?;
    let card = cards.get(pick.index)?;
    (card.name == pick.name).then_some((pick.index, pick.held))
}

/// The custom properties that place a card at `index` in a hand of `count` whose places' labels
/// hold `label_chars` characters each. Wide: its turn and drop, and how many cards sit to its left
/// and right, which bound how far its lifted chip may reach past it. On a phone: the same within
/// its row, the row, whether the next card covers it (`--covered`, 1 or 0) and so how many label
/// characters its strip must show (`--strip-ch`), and what a gathered hand moves it by: its
/// slot's [`home::NarrowOffset`] (`--gather-strips`, `--gather-ch`, `--gather-rows`) and its turn
/// in the pile (`--pile-turn`).
fn pose_style(index: usize, count: usize, label_chars: &[usize]) -> String {
    let FanPose { turn_deg, drop_rem } = fan_pose(index, count);
    let right = count.saturating_sub(index).saturating_sub(1);
    let narrow = narrow_place(index, count).unwrap_or_default();
    let covered = narrow.covered();
    let strip_chars = if covered {
        label_chars.get(index).copied().unwrap_or(0)
    } else {
        0
    };
    let offset = narrow_offset(index, label_chars).unwrap_or_default();
    let pile_turn = PILE_TURNS.get(index).copied().unwrap_or(0.0);
    format!(
        "--turn: {turn_deg:.2}deg; --drop: {drop_rem:.2}rem; --left: {index}; --right: {right}; --turn-narrow: {:.2}deg; --drop-narrow: {:.2}rem; --row-narrow: {}; --left-narrow: {}; --right-narrow: {}; --covered: {}; --strip-ch: {strip_chars}; --gather-strips: {:.1}; --gather-ch: {:.1}; --gather-rows: {}; --pile-turn: {pile_turn:.1}deg;",
        narrow.pose.turn_deg,
        narrow.pose.drop_rem,
        narrow.row,
        narrow.column,
        narrow.right(),
        u8::from(covered),
        offset.strips,
        offset.chars,
        offset.rows_below,
    )
}

/// The custom properties of a hand of `count` whose places' labels hold `label_chars` characters
/// each: its count and its outer card's turn and drop, wide and on a phone (there the top row's
/// right end, the most any card turns and drops), which size the room under the hand and a
/// phone's end corners; on a phone how far each card turns past the one before it, which widens
/// what a covered card shows toward its top, and how far the second row reaches up over the top
/// one; each phone row's label room (`a` the top row, `b` the second, zero when there is none),
/// which sizes a phone's cards; and how much a phone's gathered card grows (`--gather-scale`).
fn hand_style(count: usize, label_chars: &[usize]) -> String {
    let outer = fan_pose(count.saturating_sub(1), count);
    let top_end = count.min(NARROW_ROW).saturating_sub(1);
    let outer_narrow = narrow_place(top_end, count).unwrap_or_default().pose;
    let rows = narrow_rows(label_chars);
    let top = rows.first().copied().unwrap_or_default();
    let bottom = rows.get(1).copied().unwrap_or_default();
    let gather_scale = if rows.len() > 1 {
        GATHER_SCALE
    } else {
        GATHER_SCALE_ONE_ROW
    };
    format!(
        "--hand-count: {count}; --fan-turn: {:.2}deg; --fan-drop: {:.2}rem; --fan-turn-narrow: {:.2}deg; --fan-drop-narrow: {:.2}rem; --fan-step-narrow: {:.2}deg; --tuck-narrow: {NARROW_ROW_TUCK:.2}; --strips-a: {}; --chars-a: {}; --strips-b: {}; --chars-b: {}; --gather-scale: {gather_scale:.2};",
        outer.turn_deg,
        outer.drop_rem,
        outer_narrow.turn_deg,
        outer_narrow.drop_rem,
        narrow_turn_step(count),
        top.strips,
        top.chars,
        bottom.strips,
        bottom.chars,
    )
}

/// The class of the card at `index`, `held` or resting: the hand's card, past the phone's hand
/// when it is, and lifted when held.
fn card_class(index: usize, held: Option<Held>) -> String {
    let mut class = String::from("home-hand-card");
    if index >= NARROW_HAND {
        class.push_str(" home-hand-extra");
    }
    if held.is_some() {
        class.push_str(" lifted");
    }
    class
}

/// The hand for `hand`: its cards fanned, or card shapes while it loads. `href` gives each
/// destination's address for its link, and `on_go` goes there. `on_flavor_expired` fires once
/// when the featured card's countdown reaches zero.
#[component]
pub fn HomeHand(
    hand: Hand,
    href: Callback<Destination, String>,
    on_go: EventHandler<Destination>,
    on_flavor_expired: EventHandler,
) -> Element {
    use_card_tilt();
    use_hook(|| {
        document::eval(DRAG_JS);
        document::eval(AWAY_JS);
    });
    // The picked card and how it is held. Selected it stays lifted and shows its button, and on a
    // phone gathers the hand; inspected it stands in the middle of the window over the veil.
    let mut pick: Signal<Option<Pick>> = use_signal(|| None);
    let live = live_pick(&hand, pick.read().as_ref());
    // A pick whose card the hand no longer deals is dropped, so a card dealt into its place later
    // never comes up held.
    let stale = live.is_none() && pick.read().is_some();
    use_effect(use_reactive!(|stale| {
        if stale {
            pick.set(None);
        }
    }));
    let inspected = live
        .filter(|(_, held)| *held == Held::Inspected)
        .map(|(index, _)| index);
    use_effect(use_reactive!(|inspected| {
        let index = inspected.map_or_else(|| "-1".to_owned(), |index| index.to_string());
        document::eval(&format!(
            "{INSPECT_JS}\nwindow.__zwipeHandInspect({index});"
        ));
    }));
    let held = move |index: usize| {
        live.filter(|(picked, _)| *picked == index)
            .map(|(_, held)| held)
    };
    let count = hand.places();
    let labels = hand.label_chars();
    let Hand::Dealt { cards, first_deck } = hand else {
        return rsx! {
            div {
                class: "home-hand home-hand-ghost",
                "aria-hidden": "true",
                style: hand_style(count, &labels),
                for index in 0..count {
                    div {
                        key: "{index}",
                        class: "home-hand-card",
                        style: pose_style(index, count, &labels),
                        span { class: "home-hand-face skeleton-bar" }
                    }
                }
            }
        };
    };
    let back_index = cards.len();
    rsx! {
        ul {
            class: "home-hand",
            "aria-label": home::HAND,
            style: hand_style(count, &labels),
            "data-selected": live.map(|_| "true"),
            // An inspected card keeps its pick until the card, the veil or Escape sends it back.
            onfocusout: move |_| {
                if inspected.is_none() {
                    pick.set(None);
                }
            },
            for (index, card) in cards.into_iter().enumerate() {
                HandLink {
                    key: "{index}-{card.name}",
                    class: card_class(index, held(index)),
                    style: pose_style(index, count, &labels),
                    href: href.call(card.destination.clone()),
                    held: held(index),
                    onhold: {
                        let name = card.name.clone();
                        move |next: Option<Held>| {
                            pick.set(next.map(|held| Pick { index, name: name.clone(), held }));
                        }
                    },
                    ongo: move |destination: Destination| {
                        pick.set(None);
                        on_go.call(destination);
                    },
                    on_flavor_expired,
                    card,
                }
            }
            if first_deck {
                li {
                    class: "{card_class(back_index, None)} home-hand-back",
                    style: pose_style(back_index, count, &labels),
                    span { class: "home-hand-face",
                        img {
                            class: "home-hand-img",
                            src: standard_back_url(),
                            alt: "",
                            draggable: false,
                        }
                        span { class: "home-hand-back-body",
                            span { class: "home-hand-back-line", {home::FIRST_DECK} }
                            Button {
                                variant: ButtonVariant::Action,
                                primary: true,
                                onclick: move |_| on_go.call(Destination::CreateDeck),
                                {home::NEW_DECK}
                            }
                        }
                    }
                }
            }
        }
        // Blurs and dims the page behind an inspected card; a press on it sends the card back. It
        // follows the hand, whose mark its rules look for, and keeps focus where it is.
        div {
            class: "home-hand-veil",
            "aria-hidden": "true",
            onmousedown: move |e: MouseEvent| e.prevent_default(),
            onclick: move |_| {
                if let Some(picked) = pick.write().as_mut()
                    && picked.held == Held::Inspected
                {
                    picked.held = Held::Selected;
                }
            },
        }
    }
}

/// One card in the hand: a list item holding a link named for what the card is and its card, deck
/// or set, with its image (the card's name in the card's shape when the image fails), and beside
/// the link its label chip holding both wordings (the short one while it rests, the full one
/// while lifted), followed on the featured card by its countdown, which shows beside the full
/// wording while lifted. The chip sits outside the link so it can stack over the next card's
/// face. The item takes the presses, since a resting card is caught by its posed shape on the
/// item rather than by the link. A click or a tap focuses the link and calls `onhold` with what
/// [`after_press`] makes of the card's `held`; Enter or Space on the link does the same without
/// moving focus, and Escape anywhere in the item calls it with [`after_escape`] and leaves focus
/// on its link. A finger or a pen focuses the link on the press itself and keeps it focused, and
/// a mouse press moves focus only when it lands on the link. After the chip comes the button the
/// held card shows under it, hidden otherwise: `ongo` is its click, which never reaches the item.
/// `on_flavor_expired` fires once when the countdown reaches zero.
#[component]
fn HandLink(
    card: HandCard,
    class: String,
    style: String,
    href: String,
    held: Option<Held>,
    onhold: EventHandler<Option<Held>>,
    ongo: EventHandler<Destination>,
    on_flavor_expired: EventHandler,
) -> Element {
    let mut failed = use_signal(|| false);
    let mut loaded = use_signal(|| false);
    let mut link: Signal<Option<Rc<MountedData>>> = use_signal(|| None);
    let name = card.accessible_name();
    let destination = card.destination.clone();
    let expires_at = match card.area {
        Area::Featured(at) => Some(at),
        Area::LastDeck(_)
        | Area::Suggested
        | Area::Maybeboard
        | Area::NewestSet(_)
        | Area::MostUsed
        | Area::LastAdded => None,
    };
    rsx! {
        li {
            class,
            style,
            onpointerdown: move |e: PointerEvent| {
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
                spawn(async move {
                    if let Some(link) = link {
                        let _ = link.set_focus(true).await;
                    }
                    onhold.call(Some(after_press(held)));
                });
            },
            onkeydown: move |e: KeyboardEvent| {
                if e.key() != Key::Escape || held.is_none() {
                    return;
                }
                let link = link();
                spawn(async move {
                    if let Some(link) = link {
                        let _ = link.set_focus(true).await;
                    }
                    onhold.call(after_escape(held));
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
                    if e.key() != Key::Enter && e.key() != Key::Character(" ".into()) {
                        return;
                    }
                    e.prevent_default();
                    onhold.call(Some(after_press(held)));
                },
                // The item selects; the link only keeps the browser from following it.
                onclick: move |e: MouseEvent| e.prevent_default(),
                span { class: "home-hand-face",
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
            // One chip holding both wordings, so the lift reads as one chip changing its words.
            span { class: if expires_at.is_some() || card.area.subject().is_some() { "home-hand-labels home-hand-timed" } else { "home-hand-labels" },
                // No box of its own, except as the row above a phone's gathered card or an
                // inspected one.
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
            div { class: "home-hand-go",
                Button {
                    variant: ButtonVariant::Action,
                    onclick: move |e: MouseEvent| {
                        e.stop_propagation();
                        ongo.call(destination.clone());
                    },
                    {card.area.go_label()}
                }
            }
        }
    }
}

/// The featured card's read-only `mm:ss` chip, counting down to `expires_at` once a second.
/// `on_expired` fires once, on the first tick at or past `expires_at`.
#[component]
fn Countdown(expires_at: DateTime<Utc>, on_expired: EventHandler) -> Element {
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
        span { class: "stat-chip home-hand-countdown", {countdown(expires_at, now())} }
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    fn card(area: Area, destination: Destination) -> HandCard {
        HandCard {
            area,
            name: "Atraxa".to_owned(),
            image: Some("https://cards.scryfall.io/normal/front/a.jpg".to_owned()),
            destination,
        }
    }

    fn render(hand: Hand) -> String {
        dioxus_ssr::render_element(rsx! {
            HomeHand {
                hand,
                href: Callback::new(|d: Destination| format!("{d:?}")),
                on_go: move |_| {},
                on_flavor_expired: move |()| {},
            }
        })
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
            first_deck: false,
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
        assert!(!html.contains("home-hand-back"), "{html}");
    }

    #[test]
    fn each_card_and_the_hand_carry_the_numbers_their_room_is_sized_by() {
        let cards = (0..7)
            .map(|_| card(Area::Suggested, Destination::Commanders))
            .collect();
        let html = render(Hand::Dealt {
            cards,
            first_deck: false,
        });
        assert!(
            html.contains(
                "--hand-count: 7; --fan-turn: 12.00deg; --fan-drop: 2.00rem; --fan-turn-narrow: 8.40deg; --fan-drop-narrow: 0.43rem; --fan-step-narrow: 5.60deg; --tuck-narrow: 0.40; --strips-a: 3; --chars-a: 30; --strips-b: 2; --chars-b: 20;"
            ),
            "{html}"
        );
        assert!(
            html.contains(
                "--turn: -12.00deg; --drop: 2.00rem; --left: 0; --right: 6; --turn-narrow: -8.40deg; --drop-narrow: 0.43rem; --row-narrow: 0; --left-narrow: 0; --right-narrow: 3; --covered: 1; --strip-ch: 10;"
            ),
            "{html}"
        );
        assert!(
            html.contains(
                "--left: 3; --right: 3; --turn-narrow: 8.40deg; --drop-narrow: 0.43rem; --row-narrow: 0; --left-narrow: 3; --right-narrow: 0; --covered: 0; --strip-ch: 0;"
            ),
            "the top row's last card shows whole: {html}"
        );
        assert!(
            html.contains(
                "--left: 4; --right: 2; --turn-narrow: -5.60deg; --drop-narrow: 0.19rem; --row-narrow: 1; --left-narrow: 0; --right-narrow: 2; --covered: 1; --strip-ch: 10;"
            ),
            "the fifth card starts the second row: {html}"
        );
        assert!(html.contains("--left: 6; --right: 0;"), "{html}");
        assert!(!html.contains("--step"), "{html}");
    }

    #[test]
    fn a_new_users_hand_ends_with_the_first_deck_card_back() {
        let html = render(Hand::Dealt {
            cards: vec![card(Area::Suggested, Destination::Commanders)],
            first_deck: true,
        });
        assert!(html.contains("home-hand-back"), "{html}");
        assert!(html.contains(home::FIRST_DECK), "{html}");
        assert!(html.contains(home::NEW_DECK), "{html}");
        assert!(html.contains("backs.scryfall.io"), "{html}");
    }

    #[test]
    fn the_most_used_and_last_added_cards_wear_both_wordings_and_no_countdown() {
        let html = render(Hand::Dealt {
            cards: vec![
                card(Area::MostUsed, Destination::Playstyle),
                card(Area::LastAdded, Destination::Deck(Uuid::nil())),
            ],
            first_deck: false,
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
            first_deck: false,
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
            first_deck: false,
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
            html.contains("--strips-a: 3; --chars-a: 24; --strips-b: 2; --chars-b: 16;"),
            "the ghost makes the room a full hand's labels take: {html}"
        );
        assert!(!html.contains("<a "), "{html}");
        assert!(!html.contains("stat-chip"), "{html}");
    }

    #[test]
    fn a_mouse_drags_only_a_card_with_a_link() {
        let html = render(Hand::Dealt {
            cards: vec![card(Area::Suggested, Destination::Commanders)],
            first_deck: true,
        });
        assert!(DRAG_JS.contains("closest('.home-hand-card')"), "{DRAG_JS}");
        assert!(
            DRAG_JS.contains("':scope > .home-hand-link'"),
            "only a card with a link drags, so the first-deck card back stays put: {DRAG_JS}"
        );
        assert_eq!(
            html.matches("home-hand-link").count(),
            1,
            "the card has its link and the card back has none: {html}"
        );
    }

    #[test]
    fn the_veil_follows_the_hand_and_a_resting_hand_is_unmarked() {
        let html = render(Hand::Dealt {
            cards: vec![card(Area::Suggested, Destination::Commanders)],
            first_deck: false,
        });
        let hand_end = html.find("</ul>").expect("the hand closes");
        let veil = html
            .find(r#"<div class="home-hand-veil" aria-hidden="true">"#)
            .expect("the hand has its veil");
        assert_eq!(hand_end + "</ul>".len(), veil, "{html}");
        assert!(
            !html.contains("data-selected"),
            "a hand with nothing selected rests: {html}"
        );
        assert!(
            AWAY_JS.contains("ul.home-hand[data-selected]:not([data-inspect]) > .lifted"),
            "a press away leaves an inspected card to the veil: {AWAY_JS}"
        );
    }

    #[test]
    fn pressing_a_card_selects_then_inspects_then_selects_again() {
        assert_eq!(after_press(None), Held::Selected);
        assert_eq!(after_press(Some(Held::Selected)), Held::Inspected);
        assert_eq!(after_press(Some(Held::Inspected)), Held::Selected);
    }

    #[test]
    fn escape_steps_an_inspected_card_back_to_selected_then_into_the_hand() {
        assert_eq!(after_escape(Some(Held::Inspected)), Some(Held::Selected));
        assert_eq!(after_escape(Some(Held::Selected)), None);
        assert_eq!(after_escape(None), None);
    }

    #[test]
    fn each_card_holds_its_button_beside_its_link() {
        let html = render(Hand::Dealt {
            cards: vec![card(Area::MostUsed, Destination::Playstyle)],
            first_deck: false,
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
    fn a_hand_longer_than_a_phones_marks_the_rest_to_hide_on_a_phone() {
        let cards = (0..=NARROW_HAND)
            .map(|_| card(Area::Suggested, Destination::Commanders))
            .collect();
        let html = render(Hand::Dealt {
            cards,
            first_deck: false,
        });
        assert_eq!(html.matches("home-hand-extra").count(), 1, "{html}");
        assert!(
            html.contains("--strips-a: 3; --chars-a: 30; --strips-b: 3; --chars-b: 30;"),
            "the hidden card makes no room: {html}"
        );
    }
}
