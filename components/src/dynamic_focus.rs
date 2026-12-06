//! Dynamic focus: the motion of a strip of cards where one card is focused, the Printings' cover
//! flow and a deck's featured strip on a phone, in the Dynamic style. A drag carries the cards
//! with the finger, letting go springs them to the nearest card, carried on by the flick's speed,
//! on the card lift's spring, so the focused card settles with a slight overshoot; the cards turn
//! and shrink with the motion. The style is the user's swipe style setting, the same one the
//! swipe stacks follow; the Classic style keeps each host's own motion, and reduced motion gets
//! Classic whatever the setting.
//!
//! Rust only marks the strip and binds it. The motion runs in [`FOCUS_JS`], installed once per
//! page as `window.__zwipeFocus`: pointer moves note where the finger is and one animation frame
//! draws every card's place.

use dioxus::prelude::*;
use zwipe_core::domain::user::settings::SwipeStyle;

/// The motion, installed once per page as `window.__zwipeFocus`.
///
/// `flow(id)` binds a cover flow's stage: its cards carry their index in `data-i`, the stage the
/// host's selection in `data-at` and the count in `data-count`. It draws every card at its place
/// for a position that need not be whole, as the cover flow's slots are for whole ones, and sends
/// the host the index nearest the position whenever that changes, so the host's selection, keys
/// and Save follow the drag. A change of `data-at` from the host (a step button, a key, a tap on a
/// side card) springs the cards there.
///
/// `strip(id)` binds a featured strip's row, which then clips instead of scrolling: the cards ride
/// a sideways offset the drag sets, and letting go springs it to the nearest card's start, the
/// stops the row's own scroll snapped to. A sideways wheel moves it too and springs once the wheel
/// rests, and a card the keyboard cursor focuses springs into view.
///
/// Both take a drag only once it goes sideways; an up or down one still scrolls the page. A drag
/// swallows the click that follows it, so it never picks or opens a card.
pub(crate) const FOCUS_JS: &str = r"if (!window.__zwipeFocus) {
  const F = window.__zwipeFocus = {};
  // The card lift's spring, so a focused card settles as a lifted one does.
  const STIFF = 120, DAMP = 14;
  // How far a press moves before it is a drag, in px; how much of a drag past an end carries.
  const SLOP = 6, BAND = 0.35;
  // How far a flick's speed carries on, in seconds of it.
  const CARRY = 0.18;
  // The cover flow's slots (cover_flow.rs).
  const SHIFT0 = __SHIFT0__, SHIFT = __SHIFT__, SCALE0 = __SCALE0__, SCALE = __SCALE__, MIN_SCALE = __MIN_SCALE__, TURN = __TURN__, SHADE0 = __SHADE0__, SHADE = __SHADE__, MIN_SHADE = __MIN_SHADE__, TOP = __TOP__;
  // A featured card's turn and shrink at full speed, and the speed that is full, in px/s.
  const STRIP_TURN = 14, STRIP_SHRINK = 0.06, FULL = 1400;
  // How far a mouse drag-to-scroll coasts on, in seconds of its speed, and how much of a shifted
  // wheel makes one card's step.
  const COAST = 0.3, WHEEL_STEP = 40;
  // A featured row's edge fade, the kit's scroll-fade-x width.
  const FADE = '1.5rem';
  const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
  const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
  // A wheel's sideways movement: its own, or a vertical one with Shift held.
  const sideways = (e) => Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.shiftKey ? e.deltaY : 0;
  // The speed in px/s a pointer's trail of [time, x] ends on, none if it stopped before `at`.
  const speedOf = (trail, at) => {
    const [t0, x0] = trail[0], [t1, x1] = trail[trail.length - 1];
    return t1 > t0 && at - t1 < 80 ? (x1 - x0) / ((t1 - t0) / 1000) : 0;
  };
  const band = (p, lo, hi) => p < lo ? lo + (p - lo) * BAND : p > hi ? hi + (p - hi) * BAND : p;
  const spring = (s, to, dt) => { s.v += (STIFF * (to - s.x) - DAMP * s.v) * dt; s.x += s.v * dt; };
  const rest = (s, to, eps) => Math.abs(s.x - to) < eps && Math.abs(s.v) < eps * 10;
  const run = (m) => {
    if (m.raf) return;
    let last = performance.now();
    const tick = (t) => {
      const dt = Math.min(0.032, Math.max(0, (t - last) / 1000)); last = t;
      if (!m.el.isConnected) { m.raf = 0; return; }
      m.raf = m.frame(dt) ? requestAnimationFrame(tick) : 0;
    };
    m.raf = requestAnimationFrame(tick);
  };
  // Takes a sideways drag on m.el: m.grab() at its start, m.move(dx) as it goes, m.drop(vx) at
  // its end with its speed in px/s.
  const drag = (m) => {
    let p = null;
    m.el.addEventListener('pointerdown', (e) => {
      if (e.button || !m.el.classList.contains('dynamic-focus')) return;
      p = { id: e.pointerId, x: e.clientX, y: e.clientY, on: false, trail: [[e.timeStamp, e.clientX]] };
    });
    m.el.addEventListener('pointermove', (e) => {
      if (!p || e.pointerId !== p.id) return;
      const dx = e.clientX - p.x, dy = e.clientY - p.y;
      if (!p.on) {
        if (Math.abs(dy) > SLOP && Math.abs(dy) >= Math.abs(dx)) { p = null; return; }
        if (Math.abs(dx) <= SLOP) return;
        p.on = true; m.dragged = true;
        try { m.el.setPointerCapture(e.pointerId); } catch (_) {}
        m.grab();
      }
      p.trail.push([e.timeStamp, e.clientX]);
      while (p.trail.length > 2 && e.timeStamp - p.trail[0][0] > 100) p.trail.shift();
      m.move(dx);
      run(m);
    });
    const end = (e) => {
      if (!p || e.pointerId !== p.id) return;
      const was = p; p = null;
      if (!was.on) return;
      m.drop(speedOf(was.trail, e.timeStamp));
      run(m);
    };
    m.el.addEventListener('pointerup', end);
    m.el.addEventListener('pointercancel', end);
    m.el.addEventListener('pointerdown', () => { m.dragged = false; }, true);
  };
  // The click after a drag picks nothing. It is caught on the window, ahead of the page's own
  // handlers, which listen at the document.
  window.addEventListener('click', (e) => {
    const host = e.target.closest && e.target.closest('.dynamic-focus, .drag-scroll');
    const m = host && host.__focus;
    if (m && m.dragged) { e.preventDefault(); e.stopPropagation(); }
    if (m) m.dragged = false;
  }, true);
  // The cover flow's slot for a card `o` places from the position, `o` any number.
  const slot = (o) => {
    const a = Math.abs(o), side = Math.sign(o), near = Math.min(1, a), far = Math.max(0, a - 1);
    return {
      shift: side * (SHIFT0 * near + SHIFT * far),
      scale: a < 1 ? 1 - (1 - SCALE0) * a : Math.max(MIN_SCALE, SCALE0 - SCALE * far),
      turn: -side * TURN * near,
      shade: a < 1 ? 1 - (1 - SHADE0) * a : Math.max(MIN_SHADE, SHADE0 - SHADE * far),
      layer: TOP - Math.round(a),
    };
  };
  F.flow = (id, send) => {
    const el = document.getElementById(id);
    if (!el || el.__focus) return;
    const at = () => +el.dataset.at || 0, count = () => +el.dataset.count || 0;
    const m = el.__focus = { el, s: { x: at(), v: 0 }, raf: 0, held: false, asked: null, sent: at(), from: 0, on: el.classList.contains('dynamic-focus') };
    const pitch = () => { const c = el.querySelector('.cover-flow-card'); return Math.max(1, (c ? c.offsetWidth : 200) * SHIFT0 / 100); };
    const tell = (n) => { if (n !== m.sent) { m.sent = n; send(n); } };
    const draw = () => {
      for (const c of el.querySelectorAll('.cover-flow-card')) {
        const k = slot(+c.dataset.i - m.s.x);
        c.style.transform = `translateX(${(k.shift - 50).toFixed(2)}%) rotateY(${k.turn.toFixed(2)}deg) scale(${k.scale.toFixed(3)})`;
        c.style.zIndex = k.layer;
        c.style.setProperty('--flow-dim', (1 - k.shade).toFixed(3));
      }
    };
    m.frame = (dt) => {
      if (!el.classList.contains('dynamic-focus')) return false;
      if (m.held) { draw(); return true; }
      if (m.asked !== null && at() === m.asked) m.asked = null;
      const to = m.asked ?? at();
      spring(m.s, to, dt);
      const moving = !rest(m.s, to, 0.002);
      if (!moving) { m.s.x = to; m.s.v = 0; }
      draw();
      return moving;
    };
    m.grab = () => { m.held = true; m.from = m.s.x; m.s.v = 0; };
    m.move = (dx) => {
      const last = Math.max(0, count() - 1);
      m.s.x = band(m.from - dx / pitch(), 0, last);
      tell(clamp(Math.round(m.s.x), 0, last));
    };
    m.drop = (vx) => {
      const last = Math.max(0, count() - 1);
      m.held = false;
      m.s.v = -vx / pitch();
      m.asked = clamp(Math.round(m.s.x + m.s.v * CARRY), 0, last);
      tell(m.asked);
    };
    drag(m);
    // Classic moves the selection without the motion; when Dynamic comes back, the motion takes
    // the place from the host's selection, so the next drag starts where the cards are.
    new MutationObserver(() => {
      const on = el.classList.contains('dynamic-focus');
      if (on && !m.on) { cancelAnimationFrame(m.raf); m.raf = 0; m.held = false; m.asked = null; m.s.x = at(); m.s.v = 0; draw(); }
      m.on = on;
      m.sent = at();
      run(m);
    }).observe(el, { attributes: true, attributeFilter: ['data-at', 'class'], childList: true });
    draw();
  };
  F.strip = (id) => {
    const el = document.getElementById(id);
    if (!el || (el.__focus && el.__focus.kind === 'strip')) return;
    const m = el.__focus = { kind: 'strip', el, s: { x: 0, v: 0 }, raf: 0, held: false, to: 0, from: 0, wheel: 0, on: el.classList.contains('dynamic-focus') };
    const cards = () => [...el.querySelectorAll('.deck-featured-card')];
    const stops = () => {
      const cs = cards(), end = Math.max(0, el.scrollWidth - el.clientWidth);
      if (!cs.length) return [0];
      const first = cs[0].offsetLeft;
      return [...new Set(cs.map((c) => Math.min(end, c.offsetLeft - first)))];
    };
    const near = (x) => stops().reduce((b, p) => Math.abs(p - x) < Math.abs(b - x) ? p : b, 0);
    // A wheel moves at least a card: where it would spring back to its start, it takes the next
    // stop its way.
    const settle = (from, x) => {
      const to = near(x);
      if (to !== from || Math.abs(x - from) < WHEEL_STEP) return to;
      const ahead = stops().filter((p) => (x > from ? p > from : p < from));
      return ahead.length ? (x > from ? Math.min(...ahead) : Math.max(...ahead)) : to;
    };
    const draw = () => {
      const cs = cards();
      if (!cs.length) return;
      const pitch = Math.max(1, cs.length > 1 ? cs[1].offsetLeft - cs[0].offsetLeft : cs[0].offsetWidth);
      const speed = clamp(Math.abs(m.s.v) / FULL, 0, 1), first = cs[0].offsetLeft;
      for (const c of cs) {
        const o = (c.offsetLeft - first - m.s.x) / pitch, a = Math.min(1, Math.abs(o));
        const turn = -Math.sign(m.s.v) * STRIP_TURN * speed * (0.4 + 0.6 * a);
        const scale = 1 - STRIP_SHRINK * speed * a;
        c.style.transform = m.s.x === 0 && m.s.v === 0 ? '' : `translateX(${(-m.s.x).toFixed(2)}px) perspective(900px) rotateY(${turn.toFixed(2)}deg) scale(${scale.toFixed(3)})`;
      }
      // The edge fade shows on a side with more cards past it, as the kit's does as a row scrolls.
      el.style.setProperty('--fade-left', m.s.x > 1 ? FADE : '0px');
      el.style.setProperty('--fade-right', end() - m.s.x > 1 ? FADE : '0px');
    };
    m.frame = (dt) => {
      if (!el.classList.contains('dynamic-focus')) return false;
      if (m.held) { draw(); return true; }
      spring(m.s, m.to, dt);
      const moving = !rest(m.s, m.to, 0.2);
      if (!moving) { m.s.x = m.to; m.s.v = 0; }
      draw();
      return moving;
    };
    const end = () => Math.max(0, el.scrollWidth - el.clientWidth);
    m.grab = () => { m.held = true; m.from = m.s.x; };
    let lastX = 0, lastT = 0;
    m.move = (dx) => {
      const x = band(m.from - dx, 0, end()), t = performance.now();
      if (lastT && t > lastT) m.s.v = (x - lastX) / ((t - lastT) / 1000) * 0.5 + m.s.v * 0.5;
      lastX = x; lastT = t; m.s.x = x;
    };
    m.drop = (vx) => { m.held = false; lastT = 0; m.s.v = -vx; m.to = near(clamp(m.s.x - vx * CARRY, 0, end())); };
    drag(m);
    el.addEventListener('wheel', (e) => {
      const d = sideways(e);
      if (!d || end() <= 0 || !el.classList.contains('dynamic-focus')) return;
      e.preventDefault();
      if (!m.held) m.from = m.to;
      m.held = true;
      m.s.x = band(m.s.x + d, 0, end());
      clearTimeout(m.wheel);
      m.wheel = setTimeout(() => { m.held = false; m.to = settle(m.from, m.s.x); run(m); }, 140);
      run(m);
    }, { passive: false });
    // A style change hands the place over: Classic takes the shift as its scroll, Dynamic the
    // scroll as its shift, so the row stays put.
    new MutationObserver(() => {
      const on = el.classList.contains('dynamic-focus');
      if (on === m.on) return;
      m.on = on;
      cancelAnimationFrame(m.raf); m.raf = 0; clearTimeout(m.wheel); m.held = false;
      if (on) { m.s.x = m.to = near(el.scrollLeft); m.s.v = 0; el.scrollLeft = 0; draw(); return; }
      const x = m.to;
      m.s.x = m.s.v = m.to = 0;
      for (const c of cards()) c.style.transform = '';
      el.style.removeProperty('--fade-left'); el.style.removeProperty('--fade-right');
      el.scrollLeft = x;
    }).observe(el, { attributes: true, attributeFilter: ['class'] });
    // A card the keyboard cursor focuses springs into view: to the stop nearest the current one
    // that shows it whole. The row itself never scrolls; a scroll the focus starts is undone.
    el.addEventListener('focusin', (e) => {
      const c = e.target.closest && e.target.closest('.deck-featured-card');
      const cs = cards();
      if (!c || !cs.length || !el.classList.contains('dynamic-focus')) return;
      const pad = parseFloat(getComputedStyle(el).paddingLeft) + parseFloat(getComputedStyle(el).paddingRight);
      const o = c.offsetLeft - cs[0].offsetLeft, w = c.offsetWidth, view = el.clientWidth - pad + 1;
      const whole = stops().filter((p) => p <= o && o + w <= p + view);
      m.to = whole.length ? whole.reduce((b, p) => Math.abs(p - m.to) < Math.abs(b - m.to) ? p : b) : near(o);
      run(m);
    });
    el.addEventListener('scroll', () => { if (el.scrollLeft && el.classList.contains('dynamic-focus')) el.scrollLeft = 0; });
    if (m.on && el.scrollLeft) { m.s.x = m.to = near(el.scrollLeft); el.scrollLeft = 0; }
    draw();
  };
  F.dragScroll = (id) => {
    const el = document.getElementById(id);
    if (!el || el.__drag) return;
    const m = el.__drag = { el, dragged: false };
    if (!el.__focus) el.__focus = m;
    const end = () => Math.max(0, el.scrollWidth - el.clientWidth);
    const classic = () => el.classList.contains('drag-scroll');
    let p = null, carry = 0;
    el.addEventListener('pointerdown', (e) => {
      if (!classic()) return;
      m.dragged = false;
      if (e.pointerType !== 'mouse' || e.button || end() <= 0) return;
      p = { id: e.pointerId, x: e.clientX, from: el.scrollLeft, on: false, trail: [[e.timeStamp, e.clientX]] };
    }, true);
    el.addEventListener('pointermove', (e) => {
      if (!p || e.pointerId !== p.id) return;
      const dx = e.clientX - p.x;
      if (!p.on) {
        if (Math.abs(dx) <= SLOP) return;
        p.on = true; m.dragged = true;
        // Snapping waits for the drag to end, so the row follows the pointer.
        el.style.scrollSnapType = 'none';
        try { el.setPointerCapture(e.pointerId); } catch (_) {}
      }
      p.trail.push([e.timeStamp, e.clientX]);
      while (p.trail.length > 2 && e.timeStamp - p.trail[0][0] > 100) p.trail.shift();
      el.scrollLeft = p.from - dx;
    });
    const up = (e) => {
      if (!p || e.pointerId !== p.id) return;
      const was = p; p = null;
      if (!was.on) return;
      // It coasts on the flick's speed and lands on the row's snap stop there.
      const to = clamp(el.scrollLeft - speedOf(was.trail, e.timeStamp) * COAST, 0, end());
      el.style.scrollSnapType = '';
      el.scrollTo({ left: to, behavior: still() ? 'auto' : 'smooth' });
    };
    el.addEventListener('pointerup', up);
    el.addEventListener('pointercancel', up);
    // A shifted wheel steps a card at a time; a sideways wheel or trackpad scrolls the row itself.
    el.addEventListener('wheel', (e) => {
      if (!classic() || Math.abs(e.deltaX) >= Math.abs(e.deltaY) || !e.shiftKey || end() <= 0) return;
      e.preventDefault();
      carry += e.deltaY;
      if (Math.abs(carry) < WHEEL_STEP) return;
      const cs = el.querySelectorAll('.deck-featured-card');
      const pitch = cs.length > 1 ? cs[1].offsetLeft - cs[0].offsetLeft : el.clientWidth;
      el.scrollBy({ left: Math.sign(carry) * pitch, behavior: still() ? 'auto' : 'smooth' });
      carry = 0;
    }, { passive: false });
  };
}";

/// Whether the cards a host focuses move in the Dynamic style: the user's swipe style is
/// [`SwipeStyle::Dynamic`] (signed out, the default) and motion is not reduced. Off the browser,
/// and until it answers, it is false, so a first frame draws the Classic slots.
#[must_use]
pub(crate) fn use_dynamic_focus() -> bool {
    let style = crate::dynamic_swipe::use_swipe_style();
    let free = crate::media::use_full_motion();
    use_hook(|| {
        document::eval(&focus_js());
    });
    style == SwipeStyle::Dynamic && free()
}

/// [`FOCUS_JS`] with the cover flow's slots filled in.
fn focus_js() -> String {
    let slots = crate::cover_flow::slot_constants();
    slots.iter().fold(FOCUS_JS.to_owned(), |js, (name, value)| {
        js.replace(&format!("__{name}__"), value)
    })
}

/// Binds the cover flow stage `id` to the motion, sending each index the drag comes nearest to
/// `on_index`, for as long as the caller is up.
pub(crate) fn bind_flow(id: String, mut on_index: impl FnMut(usize) + 'static) {
    spawn(async move {
        let mut eval = document::eval(
            "const id = await dioxus.recv(); window.__zwipeFocus && window.__zwipeFocus.flow(id, (n) => dioxus.send(n)); await new Promise(() => {});",
        );
        let _sent = eval.send(id);
        while let Ok(n) = eval.recv::<usize>().await {
            on_index(n);
        }
    });
}

/// Binds the featured strip row `id` to the motion.
pub(crate) fn bind_strip(id: &str) {
    document::eval(&format!(
        "window.__zwipeFocus && window.__zwipeFocus.strip({id:?});"
    ));
}

/// Binds the Classic featured strip row `id` to a mouse: a drag scrolls it and coasts on to a
/// snap stop, and a shifted wheel steps it a card at a time.
pub(crate) fn bind_drag_scroll(id: &str) {
    document::eval(&format!(
        "window.__zwipeFocus && window.__zwipeFocus.dragScroll({id:?});"
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The slots in the motion are the cover flow's own.
    #[test]
    fn every_slot_constant_is_filled_in() {
        let js = focus_js();
        for (name, _) in crate::cover_flow::slot_constants() {
            assert!(!js.contains(&format!("__{name}__")), "{name} is left");
        }
        assert!(js.contains("SHIFT0 = 52,"), "{js}");
    }

    /// A focused card settles on the card lift's spring.
    #[test]
    fn the_spring_is_the_lifts() {
        assert!(FOCUS_JS.contains("const STIFF = 120, DAMP = 14;"));
        assert!(crate::card_lift::LIFT_JS.contains("STIFF = 120, DAMP = 14;"));
    }

    /// An up or down drag is the page's: the motion lets go of a press that moves up or down
    /// first, and only captures the pointer once it goes sideways.
    #[test]
    fn only_a_sideways_drag_is_taken() {
        assert!(FOCUS_JS.contains(
            "if (Math.abs(dy) > SLOP && Math.abs(dy) >= Math.abs(dx)) { p = null; return; }"
        ));
        let (before, after) = FOCUS_JS
            .split_once("if (Math.abs(dx) <= SLOP) return;")
            .expect("the sideways test");
        assert!(!before.contains("setPointerCapture"));
        assert!(after.contains("setPointerCapture"));
    }

    /// A drag picks and opens nothing: the click after it stops at the strip.
    #[test]
    fn the_click_after_a_drag_is_swallowed() {
        let (_, swallow) = FOCUS_JS
            .split_once("window.addEventListener('click', (e) => {")
            .expect("the window's click catch");
        assert!(
            swallow.contains("if (m && m.dragged) { e.preventDefault(); e.stopPropagation(); }")
        );
        assert!(swallow.contains("}, true);"), "in the capture phase");
    }

    /// The keyboard cursor's card springs into view, and the clipped row never scrolls under the
    /// cursor's `scrollIntoView`, which would fight the motion.
    #[test]
    fn a_focused_strip_card_springs_into_view() {
        assert!(FOCUS_JS.contains("el.addEventListener('focusin',"));
        assert!(
            FOCUS_JS.contains("const whole = stops().filter((p) => p <= o && o + w <= p + view);")
        );
        assert!(FOCUS_JS.contains(
            "el.addEventListener('scroll', () => { if (el.scrollLeft && el.classList.contains('dynamic-focus')) el.scrollLeft = 0; });"
        ));
    }

    /// The flow's place for a whole offset is the Classic slot: the near side interpolates from
    /// the middle to the first side slot, and further out steps as `flow_slot` does.
    #[test]
    fn the_flow_draws_the_classic_slots_at_whole_places() {
        assert!(FOCUS_JS.contains("shift: side * (SHIFT0 * near + SHIFT * far),"));
        assert!(FOCUS_JS.contains(
            "scale: a < 1 ? 1 - (1 - SCALE0) * a : Math.max(MIN_SCALE, SCALE0 - SCALE * far),"
        ));
        assert!(FOCUS_JS.contains("turn: -side * TURN * near,"));
        assert!(FOCUS_JS.contains("layer: TOP - Math.round(a),"));
        assert!(FOCUS_JS.contains("translateX(${(k.shift - 50).toFixed(2)}%)"));
    }

    /// Classic's drag-to-scroll takes only a mouse (touch keeps the row's own scroll), lets the
    /// row follow it with snapping held off, then coasts on the flick's speed to a snap stop.
    #[test]
    fn a_classic_strip_drags_to_scroll_with_a_mouse() {
        let (_, drag) = FOCUS_JS
            .split_once("F.dragScroll = (id) => {")
            .expect("the binder");
        assert!(drag.contains("if (e.pointerType !== 'mouse' || e.button || end() <= 0) return;"));
        assert!(drag.contains("el.style.scrollSnapType = 'none';"));
        assert!(drag.contains("el.scrollLeft = p.from - dx;"));
        assert!(drag.contains(
            "const to = clamp(el.scrollLeft - speedOf(was.trail, e.timeStamp) * COAST, 0, end());"
        ));
        assert!(drag.contains("el.style.scrollSnapType = '';"));
        assert!(drag.contains("el.scrollTo({ left: to, behavior: still() ? 'auto' : 'smooth' });"));
    }

    /// A shifted wheel moves the strip sideways in either style: Classic steps a card a notch,
    /// Dynamic carries the cards and springs once the wheel rests.
    #[test]
    fn a_shifted_wheel_moves_the_strip() {
        assert!(FOCUS_JS.contains(
            "const sideways = (e) => Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.shiftKey ? e.deltaY : 0;"
        ));
        assert!(FOCUS_JS.contains("const d = sideways(e);"));
        assert!(FOCUS_JS.contains("el.scrollBy({ left: Math.sign(carry) * pitch,"));
    }

    /// One wheel notch is less than half a wide card, so a wheel that would spring back to its
    /// start takes the next stop its way instead.
    #[test]
    fn a_wheel_notch_moves_the_dynamic_strip_a_card() {
        assert!(
            FOCUS_JS.contains("if (to !== from || Math.abs(x - from) < WHEEL_STEP) return to;")
        );
        assert!(FOCUS_JS.contains("m.to = settle(m.from, m.s.x);"));
    }

    /// Dynamic coming back to the flow takes the host's selection as its place, so a drag after
    /// Classic moved the cards starts where they are.
    #[test]
    fn the_flow_takes_the_selection_when_dynamic_comes_back() {
        assert!(FOCUS_JS.contains(
            "if (on && !m.on) { cancelAnimationFrame(m.raf); m.raf = 0; m.held = false; m.asked = null; m.s.x = at(); m.s.v = 0; draw(); }"
        ));
        assert!(FOCUS_JS.contains("attributeFilter: ['data-at', 'class'], childList: true"));
    }

    /// Switching styles keeps the row where it was and leaves no Dynamic shift on a Classic card.
    #[test]
    fn a_style_change_hands_the_place_over() {
        assert!(FOCUS_JS.contains("for (const c of cards()) c.style.transform = '';"));
        assert!(FOCUS_JS.contains("if (!el.classList.contains('dynamic-focus')) return false;"));
        assert!(
            FOCUS_JS.contains(
                "if (!c || !cs.length || !el.classList.contains('dynamic-focus')) return;"
            )
        );
        assert!(FOCUS_JS.contains("el.scrollLeft = x;"));
        assert!(FOCUS_JS.contains(
            "if (on) { m.s.x = m.to = near(el.scrollLeft); m.s.v = 0; el.scrollLeft = 0; draw(); return; }"
        ));
        assert!(FOCUS_JS.contains(
            "if (m.on && el.scrollLeft) { m.s.x = m.to = near(el.scrollLeft); el.scrollLeft = 0; }"
        ));
    }

    /// The clipped Dynamic row never scrolls, so its edge fade follows the motion's place: a side
    /// fades while more cards lie past it.
    #[test]
    fn the_dynamic_strip_fades_the_edge_with_more_past_it() {
        assert!(
            FOCUS_JS.contains("el.style.setProperty('--fade-left', m.s.x > 1 ? FADE : '0px');")
        );
        assert!(
            FOCUS_JS.contains(
                "el.style.setProperty('--fade-right', end() - m.s.x > 1 ? FADE : '0px');"
            )
        );
        let screens = include_str!("../assets/screens/screens-b.css");
        let (_, rule) = screens
            .split_once(".deck-featured-row.dynamic-focus {")
            .expect("the strip's Dynamic rule");
        let (rule, _) = rule.split_once('}').expect("its end");
        assert!(
            rule.contains("animation: none;"),
            "the scroll-driven fade is off: {rule}"
        );
    }

    /// Past two cards the third peeks in at the edge, at the same card width whatever the count.
    #[test]
    fn a_third_featured_card_peeks_in() {
        let screens = include_str!("../assets/screens/screens-b.css");
        assert!(
            screens.contains("flex: 0 0 min(14rem, calc((100% - 2 * var(--space-2)) / 2.25));")
        );
    }

    /// Under Dynamic nothing eases between the motion's frames, and the strip leaves up and down
    /// to the page.
    #[test]
    fn the_stylesheets_hand_the_motion_its_cards() {
        let magic = include_str!("../assets/magic.css");
        assert!(magic.contains(".cover-flow-stage.dynamic-focus .cover-flow-card,\n.cover-flow-stage.dynamic-focus .cover-flow-card::after {\n    transition: none;"));
        let screens = include_str!("../assets/screens/screens-b.css");
        let (_, rule) = screens
            .split_once(".deck-featured-row.dynamic-focus {")
            .expect("the strip's Dynamic rule");
        let (rule, _) = rule.split_once('}').expect("its end");
        assert!(rule.contains("overflow-x: hidden;"), "{rule}");
        assert!(rule.contains("touch-action: pan-y;"), "{rule}");
    }

    /// The focus strips follow the user's swipe style, as the swipe stacks do, and reduced motion
    /// turns them Classic.
    #[test]
    fn the_focus_follows_the_swipe_style_and_reduced_motion_is_classic() {
        let source = include_str!("dynamic_focus.rs");
        assert!(source.contains("let style = crate::dynamic_swipe::use_swipe_style();"));
        assert!(source.contains("style == SwipeStyle::Dynamic && free()"));
        let swipe = include_str!("dynamic_swipe.rs");
        assert!(swipe.contains("let style = use_swipe_style();"));
    }
}
