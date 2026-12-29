//! The popout shell: a small box set loose in the window that grows out of the button that opened
//! it and runs back into it as it closes. Send to, the Sets page's Year popout and the more options
//! menu use it. A popout is an element with the `popout` class and an id, holding a body (Send to's
//! kit [`crate::Panel`]) that it uncovers as it grows. [`use_popout`] installs the script once per page, registers the popout
//! and runs it with its `open` signal.
//!
//! The script finds its source by the button's `data-action`: the one last pressed, else the last
//! on screen. A growing popout opened by a key with no button pressed opens beside the card row
//! the focus or the pointer is on, when there is one, without growing out of it. A source inside a dock (Send to's action dock) opens the whole dock. The popout lines
//! up with the source's right edge ([`Align::End`]) or its left ([`Align::Start`]), opens downward
//! unless only the room above fits it, and follows the source through scrolls and resizes. An
//! ancestor that holds fixed boxes (a transform) is measured out, so the popout lands on its source
//! wherever it is mounted. Reduced motion skips the growth.
//!
//! A popout comes out over or beside the button that opened it, so the second press of a double
//! press is dropped: it would land on whatever the popout put there.
//!
//! A dropping popout ([`Popout::drop`], the Year popout and the more options menu) leaves its
//! source shown: it opens just under it (or over it, when only the room above fits), fading and
//! growing from that edge, and runs back the same way. It takes the focus on opening and hands it back to the source as it
//! closes.

use dioxus::prelude::*;
use orangui::use_press_hold;

/// Which edge of its source the popout lines up with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Align {
    /// The source's left edge; the popout grows rightward.
    Start,
    /// The source's right edge; the popout grows leftward.
    End,
}

impl Align {
    fn js(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::End => "end",
        }
    }
}

/// One popout, as [`use_popout`] registers it with the script.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Popout {
    /// The popout element's id.
    pub(crate) id: &'static str,
    /// The `data-action` its opening buttons carry.
    pub(crate) action: &'static str,
    /// A selector for what wraps the button as the source when the button sits inside it, as
    /// Send to's dock does; empty for the button alone.
    pub(crate) dock: &'static str,
    /// A selector for the popout's body, which holds its full size while the box morphs.
    pub(crate) body: &'static str,
    /// A selector for what closes the popout at a tap: its close button, its click-away layer,
    /// a choice that ends it. The script starts the close in that tap's own event, and the kit
    /// holds the presses after it, so a double tap's second one lands on nothing.
    pub(crate) closers: &'static str,
    /// Which edge of the source it lines up with.
    pub(crate) align: Align,
    /// Whether it drops from its source, which stays shown, instead of growing out of it.
    pub(crate) drop: bool,
    /// A selector for what takes the focus as it opens, inside it; empty to leave the focus.
    pub(crate) focus: &'static str,
}

impl Popout {
    /// The script call that registers this popout, quoting each value as a JavaScript string.
    fn register_js(self) -> String {
        let Self {
            id,
            action,
            dock,
            body,
            closers,
            align,
            drop,
            focus,
        } = self;
        let quote = |text: &str| format!("{text:?}");
        format!(
            "window.__zwipePopout.add({{ id: {}, action: {}, dock: {}, body: {}, closers: {}, align: {}, drop: {drop}, focus: {} }});",
            quote(id),
            quote(action),
            quote(dock),
            quote(body),
            quote(closers),
            quote(align.js()),
            quote(focus),
        )
    }

    /// The script call that runs `method` (open or close) on this popout.
    pub(crate) fn call_js(self, method: &str) -> String {
        format!(
            "window.__zwipePopout && window.__zwipePopout.{method}({:?});",
            self.id
        )
    }
}

/// Installs the script, registers `popout` and opens or closes it as `open` changes. `before_open`
/// runs as script ahead of each opening, for what the popout sizes first (Send to's ghost rows).
/// The popout stays mounted while closed, so it can run back in.
pub(crate) fn use_popout(popout: Popout, open: ReadSignal<bool>, before_open: &'static str) {
    use_hook(move || {
        document::eval(POPOUT_JS);
        document::eval(&popout.register_js());
    });
    use_press_hold(popout.closers);
    use_effect(move || {
        let script = if open() {
            format!("{before_open}{}", popout.call_js("open"))
        } else {
            popout.call_js("close")
        };
        document::eval(&script);
    });
}

/// The shell, installed once per page as `window.__zwipePopout`. `add` registers a popout and its
/// press tracking; `open` places it on its source and grows it out; `close` runs it back.
///
/// Opening, the popout takes its source's place: its aligned edge on the source's, and its top on
/// the source's top when it opens downward or its bottom on the source's bottom when it opens
/// upward (its body wouldn't fit below and there is more room above). With no source on screen (a
/// key opened it) it sits centered a fifth of the way down. `--popout-room` caps its height to the
/// room it has. The source hides, and the popout grows out of its box while a copy of the source's
/// face fades into the body. Run again while open, `open` only places it.
///
/// The morph holds the body at its full size underneath so nothing reflows, and takes the box's
/// background, border and corner from the source's to the panel's and back, so the close ends on
/// the source's own box. The close starts straight from the input (a closer, or Escape), ahead of
/// the app's state, so it moves on the next frame. A source off screen, or reduced motion, closes
/// it at once.
const POPOUT_JS: &str = r#"if (!window.__zwipePopout) {
  const P = window.__zwipePopout = { all: {} };
  const MS = 240, OUT_MS = 180, GAP = 4, FRAME = 17, EDGE = 8, AGAIN = 430, DRIFT = 6, EASE = 'cubic-bezier(0.23, 1, 0.32, 1)', CLOSE_EASE = 'cubic-bezier(0.25, 0.46, 0.45, 0.94)';
  const onScreen = (el) => { if (!el || !el.isConnected) return false; const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0 && r.bottom > 0 && r.top < innerHeight && r.right > 0 && r.left < innerWidth; };
  const reduced = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
  // Hands the focus back to what held it when the popout opened, else to the button it grew from.
  const refocus = (S) => {
    const back = S.opener && S.opener.isConnected ? S.opener : S.button;
    if (back && back.isConnected) back.focus({ preventScroll: true });
  };
  const out = (S) => { const pop = document.getElementById(S.id); return pop && pop.classList.contains('popout-placed') && !pop.classList.contains('popout-closing'); };
  P.add = (cfg) => {
    const S = P.all[cfg.id] || (P.all[cfg.id] = { anchor: { el: null, at: 0 } });
    Object.assign(S, cfg);
  };
  // How far a button takes presses past its own box: on a touch screen its ::before and ::after,
  // centered on it, are bigger than what it draws.
  const reach = (button) => {
    const box = button.getBoundingClientRect();
    return Math.max(0, ...['::before', '::after'].map((part) => {
      const area = getComputedStyle(button, part);
      return Math.max(parseFloat(area.width) - box.width, parseFloat(area.height) - box.height) / 2 || 0;
    }));
  };
  // Notes the button last pressed, in the capture phase ahead of every handler, so its popout can
  // open by it.
  const mark = (e) => {
    if (!(e.target instanceof Element)) return;
    for (const S of Object.values(P.all)) {
      const button = e.target.closest('[data-action="' + S.action + '"]');
      if (!button) continue;
      S.anchor = { el: button, at: performance.now(), x: down.x, y: down.y, reach: reach(button) };
      if (e.type === 'click' && e.detail && !out(S)) opened = { id: S.id, at: e.timeStamp, box: button.getBoundingClientRect() };
    }
  };
  // The second press of a double press reaches nothing: one sent within AGAIN of the click that
  // opened a popout, inside the box its button had or near where the first press landed. Near is
  // as far as the button reaches past its box, and DRIFT px more for a hand that moves between the
  // two. It goes by when the press was sent, so a page slow to draw the popout drops it too. A
  // press anywhere else goes through, and so does a key's, whose click has no detail.
  let opened = null, again = false, down = { x: 0, y: 0 };
  const dropAgain = (e) => {
    if (e.type === 'pointerdown') {
      const b = opened && opened.box, first = opened && P.all[opened.id].anchor;
      again = !!b && e.timeStamp - opened.at < AGAIN && (e.clientX >= b.left && e.clientX <= b.right && e.clientY >= b.top && e.clientY <= b.bottom || Math.hypot(e.clientX - first.x, e.clientY - first.y) <= first.reach + DRIFT);
      if (!again) down = { x: e.clientX, y: e.clientY };
    }
    if (!again || (e.type === 'click' && !e.detail)) return;
    e.preventDefault();
    e.stopImmediatePropagation();
  };
  for (const kind of ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click']) window.addEventListener(kind, dropAgain, true);
  document.addEventListener('pointerdown', mark, true);
  document.addEventListener('click', mark, true);
  document.addEventListener('click', (e) => {
    if (!(e.target instanceof Element)) return;
    for (const S of Object.values(P.all)) if (S.closers && out(S) && e.target.closest(S.closers)) P.close(S.id);
  }, true);
  // Escape closes one layer a press, the one on top: the popout drawn highest of those out, and
  // not that one while a hint, a dialog or a sheet drawn over it takes the key for itself.
  const layer = (el) => parseInt(getComputedStyle(el).zIndex, 10) || 0;
  document.addEventListener('keydown', (e) => {
    if (e.key !== 'Escape') return;
    const top = Object.values(P.all).filter(out).map((S) => ({ S, z: layer(document.getElementById(S.id)) })).sort((a, b) => b.z - a.z)[0];
    if (!top) return;
    const over = [...document.querySelectorAll('.hint-popover[data-state="open"], .alert-dialog[data-state="open"], .bottom-sheet.show')].some((el) => layer(el) > top.z);
    if (!over) P.close(top.S.id);
  }, true);
  // The arrows stay in an open popout: ← → step through its buttons in order, ↑ ↓ (or j k) go
  // to the nearest one in the row above or below, and the page under it hears none of them. A
  // field in it keeps ← → and its letters for its caret.
  document.addEventListener('keydown', (e) => {
    const typing = document.activeElement && ['INPUT', 'TEXTAREA', 'SELECT'].includes(document.activeElement.tagName);
    const key = typing ? e.key : ({ j: 'ArrowDown', k: 'ArrowUp' })[e.key] || e.key;
    if (!key.startsWith('Arrow') || e.ctrlKey || e.altKey || e.metaKey) return;
    const S = Object.values(P.all).find(out);
    const pop = S && document.getElementById(S.id);
    if (!pop) return;
    e.stopImmediatePropagation();
    if (typing && (key === 'ArrowLeft' || key === 'ArrowRight')) return;
    e.preventDefault();
    const stops = [...pop.querySelectorAll('button:not(:disabled), a[href], input, [tabindex]:not([tabindex="-1"])')].filter((b) => b.offsetParent !== null);
    if (!stops.length) return;
    const at = stops.indexOf(document.activeElement.closest && document.activeElement.closest('button, a, input, [tabindex]'));
    if (at < 0) { stops[0].focus(); return; }
    const mid = (el) => { const r = el.getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; };
    let next = null;
    if (key === 'ArrowLeft') next = stops[at - 1];
    else if (key === 'ArrowRight') next = stops[at + 1];
    else {
      const [x, y] = mid(stops[at]), down = key === 'ArrowDown';
      const ahead = stops.map((el) => [el, ...mid(el)]).filter(([, , cy]) => down ? cy > y + 4 : cy < y - 4);
      const row = ahead.reduce((best, [, , cy]) => Math.min(best, Math.abs(cy - y)), Infinity);
      next = (ahead.filter(([, , cy]) => Math.abs(Math.abs(cy - y) - row) < 4).sort((a, b) => Math.abs(a[1] - x) - Math.abs(b[1] - x))[0] || [])[0];
    }
    if (next) { next.focus(); next.scrollIntoView({ block: 'nearest' }); }
  }, true);
  // Tab and Shift+Tab go round an open popout that holds the focus, never out to the page behind.
  document.addEventListener('keydown', (e) => {
    if (e.key !== 'Tab' || e.ctrlKey || e.altKey || e.metaKey) return;
    const S = Object.values(P.all).find(out);
    const pop = S && document.getElementById(S.id);
    if (!pop || !pop.contains(document.activeElement)) return;
    const stops = [...pop.querySelectorAll('button:not(:disabled), a[href], input, [tabindex]:not([tabindex="-1"])')].filter((b) => b.offsetParent !== null && b.tabIndex >= 0 && getComputedStyle(b).visibility !== 'hidden');
    if (!stops.length) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    const at = stops.indexOf(document.activeElement);
    const next = at < 0 ? stops[0] : stops[(at + (e.shiftKey ? stops.length - 1 : 1)) % stops.length];
    next.focus();
    next.scrollIntoView({ block: 'nearest' });
  }, true);
  // A body list that scrolls ends in the gap above its first row of chips that wouldn't show
  // whole, so it never stops on half a row. Measured in the list's own frame, scrolled or not.
  // Mid-morph the box is still growing, so the fit waits for the morph to end.
  const fitRows = (pop, list) => {
    if (pop.classList.contains('popout-morphing')) { pop.fitLater = true; return; }
    pop.style.removeProperty('--popout-fit');
    if (!list || list.scrollHeight <= list.clientHeight + 1) return;
    const top = list.getBoundingClientRect().top - list.scrollTop, view = list.clientHeight;
    const cut = [...list.querySelectorAll('.chip')].map((c) => c.getBoundingClientRect()).find((c) => c.bottom - top > view);
    if (cut && cut.top - top < view) pop.style.setProperty('--popout-fit', (pop.offsetHeight - (view - (cut.top - top))) + 'px');
  };
  // Places the popout on its source; null once it isn't open. Fixed boxes inside a transformed
  // ancestor sit in that ancestor's frame, so the box is measured once placed and moved by however
  // far it missed. `fit` sizes its list to whole rows again, as it opens and on a resize; a scroll
  // only moves it, so the list's own scroll never shifts under the reader.
  const place = (S, pop, fit) => {
    if (!pop.isConnected || !pop.parentElement.classList.contains('nav-dropdown-open')) return null;
    const start = S.align === 'start';
    const vw = document.documentElement.clientWidth, vh = innerHeight;
    const list = pop.querySelector(S.body + ' > .panel-body');
    const natural = pop.offsetHeight + (list ? list.scrollHeight - list.clientHeight : 0);
    const w = pop.offsetWidth, src = S.source;
    let left, top = null, bottom = null, room, up = false, r = null;
    if (src && onScreen(src)) {
      r = src.getBoundingClientRect();
      left = start ? r.left : r.right - w;
      // A dropping popout clears its source; any other takes its place.
      const from = S.drop ? { top: r.bottom + GAP, bottom: r.top - GAP } : { top: r.top, bottom: r.bottom };
      const below = vh - from.top - EDGE, above = from.bottom - EDGE;
      up = natural > below && above > below;
      room = up ? above : below;
      if (up) bottom = from.bottom; else top = from.top;
      // A popout that takes its source's place and fits neither side uses the room on both: it
      // moves up over its source until its bottom meets the window's edge, so every row shows
      // where the screen holds them.
      if (!S.drop && natural > room) {
        up = false; bottom = null;
        top = Math.max(EDGE, Math.min(from.top, vh - EDGE - natural));
        room = vh - top - EDGE;
      }
    } else if (S.spot && onScreen(S.spot)) {
      // Beside a row it was opened for, on its right where it fits, else its left, from the row's
      // top and moved up as far as its whole height needs. It doesn't grow out of the row.
      const s = S.spot.getBoundingClientRect();
      left = s.right + GAP + w <= vw - EDGE ? s.right + GAP : s.left - GAP - w;
      top = Math.max(EDGE, Math.min(s.top, vh - EDGE - natural));
      room = vh - top - EDGE;
    } else {
      left = (vw - w) / 2; top = Math.round(vh / 5); room = vh - top - EDGE;
    }
    left = Math.max(EDGE, Math.min(left, vw - w - EDGE));
    const edge = start ? left : left + w;
    pop.classList.toggle('popout-start', start);
    pop.classList.toggle('popout-up', up);
    pop.style.setProperty('--popout-room', Math.max(120, Math.floor(room)) + 'px');
    if (fit) fitRows(pop, list);
    const set = (dx, dy) => {
      if (start) { pop.style.left = (left - dx) + 'px'; pop.style.right = 'auto'; }
      else { pop.style.left = 'auto'; pop.style.right = (vw - left - w + dx) + 'px'; }
      pop.style.top = top === null ? 'auto' : (top - dy) + 'px';
      pop.style.bottom = bottom === null ? 'auto' : (vh - bottom + dy) + 'px';
    };
    set(0, 0);
    const got = pop.getBoundingClientRect();
    const dx = start ? got.left - left : got.right - (left + w);
    const dy = top === null ? got.bottom - bottom : got.top - top;
    if (Math.abs(dx) > 0.5 || Math.abs(dy) > 0.5) set(dx, dy);
    S.edge = edge;
    return { r, edge, up };
  };
  // A copy of the source's buttons in the popout's corner.
  const face = (S, pop, src, up) => {
    const copy = document.createElement('div');
    const dock = !!S.dock && src.matches(S.dock);
    copy.className = 'popout-face' + (up ? ' popout-face-up' : '') + (dock ? ' popout-face-dock' : ' popout-face-fill');
    copy.setAttribute('aria-hidden', 'true');
    copy.innerHTML = dock ? src.innerHTML : src.outerHTML;
    copy.querySelectorAll('[data-action], [id]').forEach((e) => { e.removeAttribute('data-action'); e.removeAttribute('id'); });
    copy.querySelectorAll('.popout-source, .popout-landing').forEach((e) => e.classList.remove('popout-source', 'popout-landing'));
    // A dock's buttons have no frame of their own, so the copy sits in the corner at the dock's
    // size. A lone button's frame is the popout's own border by the end, so its copy is only
    // what's inside it, filling the box with its content centered.
    if (dock) { const r = src.getBoundingClientRect(); copy.style.width = r.width + 'px'; copy.style.height = r.height + 'px'; }
    pop.appendChild(copy);
    return copy;
  };
  // Shows the source again in the same frame its face goes, with its own transitions held so
  // it doesn't fade in a second time.
  const land = (src) => {
    src.style.transition = 'none';
    src.classList.remove('popout-source', 'popout-landing');
    void src.offsetWidth;
    src.style.transition = '';
  };
  const morph = (S, pop, copy, at, way) => {
    const body = pop.querySelector(S.body);
    const r = at.r, shift = (S.align === 'start' ? r.left : r.right) - at.edge;
    const own = getComputedStyle(pop), theirs = S.source ? getComputedStyle(S.source) : own;
    const clear = (c) => c === 'transparent' || /rgba\(.*,\s*0\)$/.test(c);
    const tint = (prop) => clear(theirs[prop]) ? own[prop] : theirs[prop];
    const full = { width: pop.offsetWidth + 'px', height: pop.offsetHeight + 'px', transform: 'none', backgroundColor: own.backgroundColor, borderColor: own.borderTopColor, borderRadius: own.borderTopLeftRadius };
    const small = { width: r.width + 'px', height: r.height + 'px', transform: 'translateX(' + shift + 'px)', backgroundColor: tint('backgroundColor'), borderColor: tint('borderTopColor'), borderRadius: theirs.borderTopLeftRadius };
    body.style.width = pop.clientWidth + 'px'; body.style.height = pop.clientHeight + 'px';
    pop.classList.add('popout-morphing');
    const opening = way === 'open';
    // The open bursts out of the source. The close moves from its first frame and slows into the
    // source, and its fades follow the box's progress (the easing is the effect's, so keyframe
    // offsets are distances, not times): the body fades over the first 55% of the way back,
    // leaving its outline to shrink onto the source's frame, and the source's face fills in over
    // the last 10%, landing with the box.
    const timing = { duration: MS, easing: opening ? EASE : CLOSE_EASE, fill: 'forwards' };
    const box = pop.animate(opening ? [small, full] : [full, small], { ...timing, fill: 'none' });
    const show = body.animate(opening ? [{ opacity: 0 }, { opacity: 0, offset: 0.1 }, { opacity: 1, offset: 0.6 }, { opacity: 1 }] : [{ opacity: 1 }, { opacity: 0, offset: 0.55 }, { opacity: 0 }], timing);
    const hide = copy.animate(opening ? [{ opacity: 1 }, { opacity: 0, offset: 0.35 }, { opacity: 0 }] : [{ opacity: 0 }, { opacity: 0, offset: 0.9 }, { opacity: 1 }], timing);
    let done = false;
    // The close counts from the input's frame, not the next one, so the first frame drawn after
    // the input already shows it moving. A frame that comes late moves it on by one frame's worth,
    // not by the time it took, so a page slow to draw plays the whole close rather than skip ahead.
    if (!opening) {
      const all = [box, show, hide];
      let last = document.timeline.currentTime;
      all.forEach((a) => { a.startTime = last; });
      const step = (t) => {
        if (done) return;
        if (t - last > 2 * FRAME) { const begin = box.startTime + (t - last - FRAME); all.forEach((a) => { a.startTime = begin; }); }
        last = t;
        requestAnimationFrame(step);
      };
      requestAnimationFrame(step);
    }
    const end = () => {
      if (done) return; done = true;
      // Content that landed mid-growth (Send to's decks) waited for this end; the box eases from
      // the size it grew to into the size and place it takes with them, rather than jumping.
      const grown = opening && pop.fitLater ? { top: pop.getBoundingClientRect().top, height: parseFloat(full.height) } : null;
      [box, show, hide].forEach((a) => a.cancel());
      copy.remove();
      body.style.width = ''; body.style.height = '';
      pop.classList.remove('popout-morphing');
      if (opening) place(S, pop, false);
      if (pop.fitLater) { pop.fitLater = false; fitRows(pop, pop.querySelector(S.body + ' > .panel-body')); }
      if (grown && !reduced()) {
        const now = pop.getBoundingClientRect();
        const dy = pop.classList.contains('popout-up') ? grown.top + grown.height - now.bottom : grown.top - now.top;
        if (Math.abs(dy) > 0.5 || Math.abs(now.height - grown.height) > 0.5) {
          pop.animate([{ transform: 'translateY(' + dy + 'px)', height: grown.height + 'px' }, { transform: 'none', height: now.height + 'px' }], { duration: OUT_MS, easing: EASE });
        }
      }
      if (!opening) {
        pop.classList.remove('popout-closing', 'popout-placed');
        if (S.source) land(S.source);
        if (S.refocus) refocus(S);
        S.refocus = false;
      }
      if (S.end === end) S.end = null;
    };
    S.end = end;
    box.finished.then(end, () => {});
  };
  // A dropping popout fades and grows from the edge by its source as it opens, and back as it
  // closes. The focus goes to its `focus` target as it opens, and back to the source as it
  // closes when the focus was inside it.
  const drop = (S, pop, at, way) => {
    const opening = way === 'open', up = pop.classList.contains('popout-up');
    const src = S.source;
    // The target can't take the focus while the popout is still hidden, so it tries again on the
    // next frame and once the drop has run.
    const focusIn = () => {
      const target = S.focus && pop.querySelector(S.focus);
      if (target && !pop.contains(document.activeElement)) target.focus({ preventScroll: true });
    };
    if (opening) {
      focusIn();
      requestAnimationFrame(focusIn);
    } else if (src && src.isConnected && pop.contains(document.activeElement)) {
      src.focus({ preventScroll: true });
    }
    const done = () => {
      if (S.end === done) S.end = null;
      if (opening) focusIn();
      else pop.classList.remove('popout-closing', 'popout-placed');
    };
    if (reduced() || (opening && !(at && at.r))) { done(); return; }
    if (!opening) pop.classList.add('popout-closing');
    const shut = { opacity: 0, transform: 'translateY(' + (up ? GAP : -GAP) + 'px) scale(0.96)' };
    const open = { opacity: 1, transform: 'none' };
    pop.style.transformOrigin = (S.align === 'start' ? 'left ' : 'right ') + (up ? 'bottom' : 'top');
    const anim = pop.animate(opening ? [shut, open] : [open, shut], { duration: opening ? MS : OUT_MS, easing: opening ? EASE : CLOSE_EASE });
    const end = () => { anim.cancel(); done(); };
    S.end = end;
    anim.finished.then(end, () => {});
  };
  P.open = (id) => {
    const S = P.all[id], pop = document.getElementById(id);
    if (!S || !pop) return;
    // Mid-morph the box's size is the animation's, not its own, so a scroll or resize then would
    // place it by a width it is only passing through; the morph's end places it instead.
    const follow = (e) => { if (pop.classList.contains('popout-morphing')) return; if (!place(S, pop, e.type === 'resize')) { removeEventListener('resize', follow); removeEventListener('scroll', follow, true); if (S.follow === follow) S.follow = null; } };
    if (pop.classList.contains('popout-placed') && !pop.classList.contains('popout-closing')) {
      // Run again mid-growth (its list landing), it waits for the morph's end to place and fit.
      if (pop.classList.contains('popout-morphing')) { pop.fitLater = true; return; }
      place(S, pop, true);
      return;
    }
    if (S.end) S.end();
    const pressed = S.anchor;
    let button = pressed.el && performance.now() - pressed.at < 2000 && onScreen(pressed.el) ? pressed.el : null;
    // Opened by a key with no button pressed, a growing popout acts on the card row the focus
    // or the pointer is on, so it opens beside that row instead of at a button elsewhere.
    // A row drawn by its contents alone has no box, so the row it sits in stands for it.
    let focused = document.activeElement && document.activeElement.closest ? document.activeElement.closest('[data-row]') : null;
    while (focused && !onScreen(focused)) focused = focused.parentElement && focused.parentElement.closest('[data-row]');
    const spot = button || S.drop ? null : [focused, ...[...document.querySelectorAll('[data-row]:hover')].reverse()].find(onScreen) || null;
    if (!button && !spot) { const shown = [...document.querySelectorAll('[data-action="' + S.action + '"]')].filter(onScreen); button = shown[shown.length - 1] || null; }
    S.source = button ? ((S.dock && button.closest(S.dock)) || button) : null;
    S.spot = spot;
    S.button = button || spot;
    // What held the focus as it opened (a hand card's link, a row's own control), which a key-opened
    // popout hands it back to: no button of its own was pressed, and the page behind may show none.
    const held = document.activeElement;
    S.opener = held && held !== document.body && !pop.contains(held) ? held : null;
    if (S.follow) { removeEventListener('resize', S.follow); removeEventListener('scroll', S.follow, true); }
    S.follow = follow;
    addEventListener('resize', follow);
    addEventListener('scroll', follow, true);
    const at = place(S, pop, true);
    pop.classList.add('popout-placed');
    if (S.drop) { drop(S, pop, at, 'open'); return; }
    // The source hides as the popout grows out of it, which would drop its focus on the page, so
    // the target tries for the focus every frame until it holds it or the growth is over.
    const until = performance.now() + MS + 4 * FRAME;
    const focusIn = () => {
      const target = S.focus && pop.querySelector(S.focus);
      if (!target || !pop.classList.contains('popout-placed') || pop.classList.contains('popout-closing')) return;
      if (!pop.contains(document.activeElement)) target.focus({ preventScroll: true });
      if (!pop.contains(document.activeElement) && performance.now() < until) requestAnimationFrame(focusIn);
    };
    focusIn();
    if (!at || !at.r || reduced()) { if (S.source) S.source.classList.add('popout-source'); return; }
    const copy = face(S, pop, S.source, at.up);
    S.source.classList.add('popout-source');
    morph(S, pop, copy, at, 'open');
  };
  P.close = (id) => {
    const S = P.all[id], pop = document.getElementById(id);
    if (!S || !pop || !pop.classList.contains('popout-placed') || pop.classList.contains('popout-closing')) return;
    // Closed, its button opens it again at once.
    if (opened && opened.id === id) opened = null;
    if (S.end) S.end();
    if (S.drop) { drop(S, pop, null, 'close'); return; }
    const src = S.source;
    // The focus goes back to the source once it shows again, when it was in the popout.
    S.refocus = pop.contains(document.activeElement);
    const shown = src && src.isConnected && (() => { const r = src.getBoundingClientRect(); return r.width > 0 && r.height > 0 && r.bottom > 0 && r.top < innerHeight; })();
    if (!shown || reduced()) {
      pop.classList.remove('popout-placed');
      if (src) land(src);
      if (S.refocus) refocus(S);
      S.refocus = false;
      return;
    }
    pop.classList.add('popout-closing');
    const up = pop.classList.contains('popout-up');
    const at = { r: src.getBoundingClientRect(), edge: S.edge, up };
    const copy = face(S, pop, src, up);
    // Until its face has landed the source stays unseen but takes taps, so a tap on it mid-close
    // reopens.
    src.style.transition = 'none';
    src.classList.add('popout-landing');
    src.classList.remove('popout-source');
    morph(S, pop, copy, at, 'close');
  };
}"#;

#[cfg(test)]
mod tests {
    use super::{Align, POPOUT_JS, Popout};

    /// The close's start: its three animations, the frame step and its first call.
    fn close_start() -> Vec<&'static str> {
        POPOUT_JS
            .lines()
            .skip_while(|line| !line.contains("const all = [box, show, hide]"))
            .take(12)
            .collect()
    }

    fn has(start: &[&str], text: &str) -> bool {
        start.iter().any(|line| line.contains(text))
    }

    #[test]
    fn the_close_counts_from_the_input_frame() {
        let start = close_start();
        assert!(
            has(&start, "let last = document.timeline.currentTime"),
            "{start:?}"
        );
        assert!(has(&start, "a.startTime = last"), "{start:?}");
    }

    #[test]
    fn a_late_frame_moves_the_close_by_one_frame() {
        let start = close_start();
        assert!(has(&start, "if (t - last > 2 * FRAME)"), "{start:?}");
        assert!(
            has(&start, "box.startTime + (t - last - FRAME)"),
            "{start:?}"
        );
        assert!(has(&start, "if (done) return;"), "{start:?}");
        assert!(POPOUT_JS.contains("FRAME = 17"), "a frame at 60 Hz");
    }

    #[test]
    fn the_close_starts_from_the_input_and_the_source_shows_as_it_lands() {
        assert!(
            POPOUT_JS.contains("addEventListener('click', (e)")
                && POPOUT_JS.contains("addEventListener('keydown'"),
            "the close starts in the input's own event"
        );
        assert!(
            POPOUT_JS.contains("easing: opening ? EASE : CLOSE_EASE"),
            "the close has an easing that moves from its first frame"
        );
        assert!(
            POPOUT_JS.contains("classList.add('popout-landing')"),
            "the source stays unseen while the popout runs back"
        );
    }

    #[test]
    fn a_closer_tap_closes_every_popout_that_is_out() {
        assert!(
            POPOUT_JS
                .contains("if (S.closers && out(S) && e.target.closest(S.closers)) P.close(S.id);"),
            "a tap on a closer (its x, its click-away layer) closes it"
        );
    }

    #[test]
    fn escape_closes_only_the_layer_on_top() {
        let (_, escape) = POPOUT_JS
            .split_once("if (e.key !== 'Escape') return;")
            .expect("the Escape listener");
        let (escape, _) = escape.split_once("}, true);").expect("its end");
        assert!(
            !escape.contains("for (const S of Object.values(P.all))"),
            "never every popout at once: {escape}"
        );
        assert!(
            escape.contains("Object.values(P.all).filter(out).map((S) => ({ S, z: layer(document.getElementById(S.id)) })).sort((a, b) => b.z - a.z)[0];"),
            "of the popouts out, the one drawn highest: {escape}"
        );
        assert!(
            escape.contains(r#"document.querySelectorAll('.hint-popover[data-state="open"], .alert-dialog[data-state="open"], .bottom-sheet.show')].some((el) => layer(el) > top.z);"#),
            "a hint, a dialog or a sheet over it keeps the key: {escape}"
        );
        assert!(
            escape.contains("if (!over) P.close(top.S.id);"),
            "one close a press: {escape}"
        );
        assert_eq!(escape.matches("P.close(").count(), 1, "{escape}");
    }

    #[test]
    fn the_second_press_of_a_double_press_that_opens_a_popout_reaches_nothing() {
        for (part, why) in [
            (
                "if (e.type === 'click' && e.detail && !out(S)) opened = { id: S.id, at: e.timeStamp, box: button.getBoundingClientRect() };",
                "a press that opens one is noted with its time and its button's box",
            ),
            (
                "e.timeStamp - opened.at < AGAIN && (e.clientX >= b.left && e.clientX <= b.right && e.clientY >= b.top && e.clientY <= b.bottom || Math.hypot(e.clientX - first.x, e.clientY - first.y) <= first.reach + DRIFT)",
                "only a press sent soon after, in that box, is dropped",
            ),
            ("AGAIN = 430", "no longer than the kit's press hold"),
            (
                "if (!again || (e.type === 'click' && !e.detail)) return;",
                "a key's press goes through",
            ),
            (
                "for (const kind of ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click']) window.addEventListener(kind, dropAgain, true);",
                "the whole press is dropped, ahead of every handler on the page",
            ),
            (
                "if (opened && opened.id === id) opened = null;",
                "once closed, its button opens it again at once",
            ),
        ] {
            assert!(POPOUT_JS.contains(part), "{why}");
        }
    }

    #[test]
    fn a_dropping_popout_keeps_its_source_and_hands_the_focus_back() {
        assert!(
            POPOUT_JS.contains("if (S.drop) { drop(S, pop, at, 'open'); return; }")
                && POPOUT_JS.contains("if (S.drop) { drop(S, pop, null, 'close'); return; }"),
            "it never hides its source behind a morph"
        );
        assert!(
            POPOUT_JS.contains("top: r.bottom + GAP"),
            "it opens clear of its source"
        );
        assert!(
            POPOUT_JS.contains("const target = S.focus && pop.querySelector(S.focus);")
                && POPOUT_JS.contains("pop.contains(document.activeElement)) {\n      src.focus("),
            "the focus goes in as it opens and back to the source as it closes"
        );
    }

    #[test]
    fn a_registration_quotes_every_value() {
        let popout = Popout {
            id: "demo-popout",
            action: "demo",
            dock: "",
            body: ".demo-body",
            closers: ".demo-backdrop, [data-x=\"y\"]",
            align: Align::End,
            drop: false,
            focus: "",
        };
        assert_eq!(
            popout.register_js(),
            r#"window.__zwipePopout.add({ id: "demo-popout", action: "demo", dock: "", body: ".demo-body", closers: ".demo-backdrop, [data-x=\"y\"]", align: "end", drop: false, focus: "" });"#
        );
        assert_eq!(
            popout.call_js("open"),
            r#"window.__zwipePopout && window.__zwipePopout.open("demo-popout");"#
        );
        assert_eq!(Align::Start.js(), "start");
    }
}
