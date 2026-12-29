//! Cards, rows and groups settling into place instead of snapping when a
//! control reorders, adds or removes them: a board, Group by, Show, Sort or
//! filter chip, a row's action, an undo.
//!
//! The page marks what moves and what moves it:
//! - a container marked [`SCOPE`] holds the things that settle, each named by
//!   `data-row`, `data-fold` (a group) or `data-settle-key`. A keyed thing
//!   inside a group settles relative to it, so it rides along with its
//!   group's move;
//! - a click or typing inside an element marked [`TRIGGER`], a click on a
//!   row's action button inside a scope or on a toast's button, or one of
//!   [`KEYS`] outside a text field starts a watch. Opening a row, folding a
//!   group or folding them all ([`NOT_TRIGGERS`]) never does.
//!
//! A trigger notes where every keyed thing sits, once, before the page's own
//! handler changes anything. For [`WATCH_MS`] after it, each change to a
//! scope is caught by a mutation observer, in the task that made it and so
//! before the browser paints it, and measured at most once a frame. Only
//! what can have moved is measured again: the groups, the things outside
//! any group, and the things inside the groups the change touched. Then:
//! - one that moved more than [`JUMP_PX`], or [`STRIP_PX`] in the stacks, slides from where it
//!   showed to where it is, each move added on top of any still running, unless a tap
//!   stack's push is easing it; outside any group, one that would travel
//!   more than [`FAR_PX`] cross-fades instead: a copy fades out where it was as it fades in at its
//!   new place;
//! - a new one fades in;
//! - one that left fades out where it was, as a copy laid over the page.
//!
//! A scope that also carries [`NO_COPIES`] leaves no copies: what leaves it goes at once and a far
//! move only fades in at its new place.
//!
//! A change with no click or key behind it, such as the OS back, starts a
//! watch through [`watch`] before it changes anything.
//!
//! The reader's own scroll during a watch is no move: what was noted goes with the page.
//!
//! Every move runs on the kit's `--ease-enter` over [`SETTLE_MS`]. Under
//! `prefers-reduced-motion` nothing is watched.
//!
//! From a trigger until the last slide it can start is over, reduced motion included, the
//! browser's scroll anchoring is off, so the page keeps its scroll position while things move.

use dioxus::prelude::*;

/// The attribute that marks a control row whose clicks settle the page.
pub const TRIGGER: &str = "data-settle";

/// The attribute that marks a container whose keyed contents settle.
pub const SCOPE: &str = "data-settle-scope";

/// The attribute that keeps a [`SCOPE`] from laying copies of what leaves over the page.
pub const NO_COPIES: &str = "data-settle-no-copies";

/// How long one thing takes to settle, in milliseconds, in line with the folds.
pub const SETTLE_MS: u32 = 250;

/// The most of a slide one frame may show, in milliseconds: a little over a frame at 60 a second.
pub const PACE_MS: u32 = 20;

/// How long a trigger keeps the page watched, in milliseconds: long enough to
/// cover the render after a server answer.
pub const WATCH_MS: u32 = 900;

/// The smallest move that counts as a jump, in pixels.
pub const JUMP_PX: u32 = 40;

/// The smallest move that counts as a jump in the stacks, in pixels: a card there shows only a
/// strip of itself, about 32 pixels on a phone, and that is how far one card moves the rest.
pub const STRIP_PX: u32 = 16;

/// The longest slide a thing outside any group takes, in pixels: one that would travel farther,
/// such as a Decks list row crossing the grid as a filter drops the rows before it, cross-fades
/// from where it was to its new place instead of sweeping across the rows leaving.
pub const FAR_PX: u32 = 200;

/// The entrances a keyed thing runs as it mounts, which a move in the page's tree starts over: a
/// thing that stays has them finished at once, and a gone thing's copy runs none.
const ENTRANCES: &str = "row-enter, content-enter, content-enter-delayed, chip-in";

/// Controls inside a [`TRIGGER`] row that never start a watch, since they
/// fold rather than reorder: the deck page's fold-all button and the Decks
/// list's Tags fold. A watch over a fold slides the rows under it from where
/// they were while the fold's own height transition still moves them, which
/// jitters.
pub const NOT_TRIGGERS: &str = ".deck-fold-all, .deck-tags-fold";

/// The keys that start a watch outside a text field, as `KeyboardEvent.key`:
/// the deck page's undo, board moves, star and quantity steps.
pub const KEYS: [&str; 7] = ["u", "U", "m", "s", "S", "-", "+"];

/// The script, installed once per page by [`use_settle`].
const SETTLE_JS: &str = r"
(() => {
  if (window.__zwSettle) return;
  window.__zwSettle = true;
  const MS = __MS__, WATCH = __WATCH__, JUMP = __JUMP__, FAR = __FAR__, STRIP = __STRIP__, PACE = __PACE__, KEYS = __KEYS__;
  const ENTRANCES = new Set('__ENTRANCES__'.split(', '));
  const reduce = () => window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const ease = () => getComputedStyle(document.documentElement).getPropertyValue('--ease-enter').trim() || 'ease-out';
  const KEYED = '[data-row], [data-fold], [data-settle-key]';
  const keyOf = (el) => el.hasAttribute('data-settle-key') ? 'k:' + el.getAttribute('data-settle-key')
    : el.hasAttribute('data-fold') ? 'f:' + el.getAttribute('data-fold') : 'r:' + el.getAttribute('data-row');
  const scopes = () => [...document.querySelectorAll('[data-settle-scope]')];
  // The group a thing sits in, or null outside any group.
  const groupOf = (el, scope) => {
    const up = el.parentElement && el.parentElement.closest('[data-fold]');
    return up && scope.contains(up) ? up : null;
  };
  const parentItem = (el, scope) => {
    const up = el.parentElement && el.parentElement.closest(KEYED);
    return up && scope.contains(up) ? up : null;
  };
  const own = (el) => {
    const t = getComputedStyle(el).translate;
    if (!t || t === 'none') return [0, 0];
    const [x, y] = t.split(' ').map(parseFloat);
    return [x || 0, y || 0];
  };
  // A keyed wrapper drawn as `display: contents` has no box of its own, so
  // its first child is measured and moved in its place.
  const boxOf = (el) => (getComputedStyle(el).display === 'contents' && el.firstElementChild) || el;
  // What scrolls a scope: itself or its nearest ancestor that does, else the page.
  const scroller = (scope) => {
    for (let box = scope; box; box = box.parentElement) {
      const y = getComputedStyle(box).overflowY;
      if ((y === 'auto' || y === 'scroll') && box.scrollHeight > box.clientHeight) return box;
    }
    return document.scrollingElement;
  };
  // How far each scroller was down when its scopes were last measured.
  const tops = new Map();
  // Where each keyed thing sits. `touched` names the groups whose insides to
  // measure (scope index and group key); null measures everything.
  const snapshot = (touched) => {
    const found = new Map();
    scopes().forEach((scope, s) => {
      const holder = scroller(scope);
      tops.set(holder, holder.scrollTop);
      for (const el of scope.querySelectorAll(KEYED)) {
        if (el.closest('[data-settle-ghost]')) continue;
        const group = groupOf(el, scope);
        const groupKey = group ? s + '|' + keyOf(group) : null;
        if (touched && groupKey && !el.hasAttribute('data-fold') && !touched.has(groupKey)) continue;
        const key = s + '|' + keyOf(el);
        if (found.has(key)) continue;
        const box = boxOf(el);
        const r = box.getBoundingClientRect();
        if (r.width === 0 && r.height === 0) continue;
        const up = parentItem(el, scope);
        const [tx, ty] = own(box);
        const ax = r.left - tx, ay = r.top - ty;
        let x = ax, y = ay;
        let parent = null;
        if (up) {
          // Against the group's box as it shows, its own moves included, so
          // a thing rides along with its group's move.
          const pr = boxOf(up).getBoundingClientRect();
          x -= pr.left; y -= pr.top;
          parent = s + '|' + keyOf(up);
        }
        found.set(key, { el: box, x, y, ax, ay, rect: r, parent, group: groupKey, scope, holder });
      }
    });
    return found;
  };
  // The groups a batch of changes touched; undefined when none reached a
  // scope. Groups and things outside any group are measured either way.
  const touchedBy = (records) => {
    const all = scopes();
    const touched = new Set();
    let inScope = false;
    for (const r of records) {
      const target = r.target instanceof Element ? r.target : r.target.parentElement;
      if (!target || target.closest('[data-settle-ghost]')) continue;
      const s = all.findIndex((scope) => scope.contains(target));
      if (s < 0) continue;
      inScope = true;
      const group = target.closest('[data-fold]');
      if (group && all[s].contains(group)) touched.add(s + '|' + keyOf(group));
      for (const n of [...r.addedNodes, ...r.removedNodes]) {
        if (n instanceof Element && n.hasAttribute('data-fold')) touched.add(s + '|' + keyOf(n));
      }
    }
    return inScope ? touched : undefined;
  };
  // A stack just put on the page skips its layout until the browser finds it on the screen, and
  // meanwhile stands at a guessed height, which moves what is under it. It is laid out at once,
  // so what is measured is where things stay.
  const layOut = (records) => {
    for (const r of records) for (const n of r.addedNodes) {
      if (!(n instanceof HTMLElement) || !n.hasAttribute('data-fold')) continue;
      n.style.contentVisibility = 'visible';
      requestAnimationFrame(() => requestAnimationFrame(() => { n.style.contentVisibility = ''; }));
    }
  };
  let prev = null, until = 0, observer = null, measured = false, queued = null;
  // `timing` is the check's, read once: reading the easing here would restyle the page once per
  // copy, each copy just added to it. `base` is where the scope's copies are placed from, also
  // read once a check. The copy goes back into the scope it left, so it scrolls and stacks with the
  // page and never rises over the nav or a drawer.
  const ghost = (old, timing, base) => {
    if (!base || !old.scope.isConnected || old.scope.hasAttribute('data-settle-no-copies')) return;
    const copy = old.el.cloneNode(true);
    copy.setAttribute('data-settle-ghost', '');
    for (const keyed of [copy, ...copy.querySelectorAll(KEYED)]) {
      keyed.removeAttribute('data-row'); keyed.removeAttribute('data-fold'); keyed.removeAttribute('data-settle-key');
    }
    Object.assign(copy.style, {
      position: 'absolute', left: (old.rect.left - base.left) + 'px', top: (old.rect.top - base.top) + 'px',
      width: old.rect.width + 'px', height: old.rect.height + 'px', margin: '0',
      pointerEvents: 'none', boxSizing: 'border-box', translate: 'none', animation: 'none',
    });
    // Nothing inside the copy runs an entrance again, which would blank it (the app's rows and
    // their art fade in on mount).
    for (const inner of copy.querySelectorAll('*')) inner.style.animation = 'none';
    old.scope.appendChild(copy);
    copy.animate([{ opacity: 1 }, { opacity: 0 }], timing)
      .finished.then(() => copy.remove(), () => copy.remove());
  };
  // The origin an absolute copy in `scope` is placed from: its containing block's padding box,
  // scroll included, in the viewport's coordinates.
  const baseOf = (scope) => {
    let holder = scope;
    while (holder && holder !== document.body && getComputedStyle(holder).position === 'static') holder = holder.parentElement;
    if (!holder || holder === document.body) return { left: -window.scrollX, top: -window.scrollY };
    const r = holder.getBoundingClientRect();
    return { left: r.left + holder.clientLeft - holder.scrollLeft, top: r.top + holder.clientTop - holder.scrollTop };
  };
  // Carries the slides along at most PACE a frame. The page redraws again as the server answers,
  // and a slide left to the clock would be most of the way along before that slow frame showed.
  // Firefox runs a slide off the page's own thread, where a slow frame never stops it.
  const pace = (slides) => {
    if ('MozAppearance' in document.documentElement.style) return;
    let at = performance.now(), ran = 0;
    const step = () => {
      const now = performance.now();
      ran += Math.min(now - at, PACE);
      at = now;
      if (ran >= MS) { for (const slide of slides) slide.finish(); return; }
      for (const slide of slides) { slide.pause(); slide.currentTime = ran; }
      requestAnimationFrame(step);
    };
    step();
  };
  // Measures what the change can have moved and moves what jumped.
  const check = (touched) => {
    if (!prev) return;
    const now = snapshot(touched);
    const timing = { duration: MS, easing: ease() };
    const fresh = new Set();
    const slides = [];
    const bases = new Map();
    for (const [key, cur] of now) {
      const old = prev.get(key);
      if (!old) {
        fresh.add(key);
        if (cur.parent && fresh.has(cur.parent)) continue;
        cur.el.animate([{ opacity: 0 }, { opacity: 1 }], timing);
        continue;
      }
      // A thing the page moved in its tree runs its entrance again, which blanks it a frame.
      for (const a of cur.el.getAnimations()) if (ENTRANCES.has(a.animationName)) a.finish();
      const sameGroup = old.parent === cur.parent;
      const dx = sameGroup ? old.x - cur.x : old.ax - cur.ax;
      const dy = sameGroup ? old.y - cur.y : old.ay - cur.ay;
      const off = Math.hypot(dx, dy);
      if (off < STRIP || (off < JUMP && !cur.el.closest('.deck-stacks'))) continue;
      // A tap stack's push eases its own cards and stacks.
      if (cur.el.getAnimations().some((a) => a.id === 'stack-push')) continue;
      // A far move cross-fades: a copy fades out where the thing showed as it fades in at its new
      // place, so it never drops out of sight at once.
      if (!old.parent && !cur.parent && !key.includes('|f:') && off > FAR) {
        if (!bases.has(old.scope)) bases.set(old.scope, old.scope.isConnected ? baseOf(old.scope) : null);
        ghost(old, timing, bases.get(old.scope));
        cur.el.animate([{ opacity: 0 }, { opacity: 1 }], timing);
        continue;
      }
      const slide = cur.el.animate([{ translate: dx + 'px ' + dy + 'px' }, { translate: '0px 0px' }], { ...timing, composite: 'add' });
      slide.pause();
      slides.push(slide);
    }
    // The first frame of a change is slow to draw, and a slide run from here would be most of the
    // way along before anything showed, so the slides wait at their start until it has.
    if (slides.length) requestAnimationFrame(() => requestAnimationFrame(() => {
      for (const slide of slides) slide.play();
      pace(slides);
    }));
    // Only what was measured can have left: a thing in an untouched group
    // is still where it was.
    const gone = [];
    for (const [key, old] of prev) {
      if (now.has(key)) continue;
      if (touched && old.group && !touched.has(old.group) && !key.includes('|f:')) continue;
      gone.push(key);
    }
    const goneSet = new Set(gone);
    // A gone thing whose keyed contents all still show moved apart, as a regroup moves every
    // card to a new group: its contents slide to their places, so it leaves no copy.
    const scattered = (key) => {
      let any = false;
      for (const [k, o] of prev) {
        if (o.parent !== key) continue;
        any = true;
        if (!now.has(k)) return false;
      }
      return any;
    };
    for (const key of gone) {
      const old = prev.get(key);
      if (!(old.parent && goneSet.has(old.parent)) && !scattered(key)) {
        if (!bases.has(old.scope)) bases.set(old.scope, old.scope.isConnected ? baseOf(old.scope) : null);
        ghost(old, timing, bases.get(old.scope));
      }
      prev.delete(key);
    }
    for (const [key, cur] of now) prev.set(key, cur);
  };
  const stop = () => {
    if (observer) observer.disconnect();
    observer = null;
    prev = null;
    queued = null;
    tops.clear();
  };
  const changed = (records) => {
    if (performance.now() > until) { stop(); return; }
    const touched = touchedBy(records);
    if (touched === undefined) return;
    layOut(records);
    if (!measured) {
      measured = true;
      requestAnimationFrame(() => {
        measured = false;
        if (queued) { const t = queued; queued = null; check(t); }
      });
      check(touched);
      return;
    }
    // A second batch in the same frame waits for the next one.
    if (!queued) queued = new Set();
    for (const g of touched) queued.add(g);
  };
  // Turns the browser's scroll anchoring off on every scope's scroller until the last slide a
  // watch can start is over. Firefox anchors to a row by where its slide shows it, so once a row
  // leaves and the next one becomes the anchor, the page scrolls after that row's slide.
  const held = new Set();
  let release = null;
  const hold = () => {
    for (const scope of scopes()) {
      const box = scroller(scope);
      box.style.overflowAnchor = 'none';
      held.add(box);
    }
    clearTimeout(release);
    release = setTimeout(() => {
      for (const box of held) box.style.overflowAnchor = '';
      held.clear();
    }, WATCH + MS);
  };
  // The reader's own scroll during a watch carries what was noted along with the page, so it is
  // no move to slide. A scroll the change itself cut short, at the page's end, reads as measured
  // with the change and slides with it.
  document.addEventListener('scroll', (e) => {
    const holder = e.target === document ? document.scrollingElement : e.target;
    if (!prev || !tops.has(holder)) return;
    const by = holder.scrollTop - tops.get(holder);
    tops.set(holder, holder.scrollTop);
    if (!by) return;
    for (const [key, old] of prev) {
      if (old.holder !== holder) continue;
      const { left, top, width, height } = old.rect;
      prev.set(key, { ...old, ay: old.ay - by, y: old.parent ? old.y : old.y - by, rect: { left, top: top - by, width, height } });
    }
  }, true);
  // A row still opening or shutting pushes the ones below it a little every frame with no change
  // to catch, so what was noted follows them, or the next slide would start where they were.
  const folding = () => scopes().some((scope) => scope.getAnimations({ subtree: true }).some((a) => a.transitionProperty === 'grid-template-rows'));
  let following = false;
  const follow = () => {
    following = !!prev && folding();
    if (!following) return;
    if (!queued) prev = snapshot(null);
    requestAnimationFrame(follow);
  };
  document.addEventListener('transitionrun', (e) => {
    if (e.propertyName === 'grid-template-rows' && !following) follow();
  }, true);
  const watch = () => {
    hold();
    if (reduce()) return;
    until = performance.now() + WATCH;
    // A trigger during a running watch notes the places afresh, after any change still waiting for
    // its frame: a row opened or shut since moved the rest without a check.
    if (queued) { const t = queued; queued = null; check(t); }
    prev = snapshot(null);
    if (!following) follow();
    if (observer) return;
    observer = new MutationObserver(changed);
    observer.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ['class', 'hidden', 'open'] });
    setTimeout(function end() { if (performance.now() < until) setTimeout(end, until - performance.now()); else stop(); }, WATCH);
  };
  window.__zwSettleWatch = watch;
  const TRIGGERS = '[data-settle], [data-settle-scope] .card-action-btn, .toast-container button';
  // Controls in a trigger row that fold or show rather than reorder.
  const NOT_TRIGGERS = '__SKIP__';
  document.addEventListener('click', (e) => {
    const t = e.target;
    if (t instanceof Element && t.closest(TRIGGERS) && !t.closest(NOT_TRIGGERS)) watch();
  }, true);
  document.addEventListener('input', (e) => {
    if (e.target instanceof Element && e.target.closest('[data-settle]')) watch();
  }, true);
  document.addEventListener('keydown', (e) => {
    const t = e.target;
    if (t instanceof Element && t.closest('input, textarea, select, [contenteditable]')) return;
    if ((e.ctrlKey || e.metaKey) && (e.key === 'z' || e.key === 'Z')) { watch(); return; }
    if (!e.ctrlKey && !e.metaKey && !e.altKey && KEYS.includes(e.key)) watch();
  }, true);
})();
";

/// The script with its numbers filled in.
fn script() -> String {
    SETTLE_JS
        .replace("__MS__", &SETTLE_MS.to_string())
        .replace("__WATCH__", &WATCH_MS.to_string())
        .replace("__JUMP__", &JUMP_PX.to_string())
        .replace("__FAR__", &FAR_PX.to_string())
        .replace("__STRIP__", &STRIP_PX.to_string())
        .replace("__PACE__", &PACE_MS.to_string())
        .replace("__ENTRANCES__", ENTRANCES)
        .replace("__KEYS__", &format!("{KEYS:?}"))
        .replace("__SKIP__", NOT_TRIGGERS)
}

/// Installs the settling on the page, once per document: every scope on the
/// page settles from then on.
pub fn use_settle() {
    use_hook(|| {
        document::eval(&script());
    });
}

/// The script [`watch`] runs: the installed settling's watch, when there is one.
const WATCH_JS: &str = "window.__zwSettleWatch && window.__zwSettleWatch();";

/// [`WATCH_JS`] answering once it has run, for [`watched`].
const WATCHED_JS: &str = "window.__zwSettleWatch && window.__zwSettleWatch(); return true;";

/// Starts a watch from a change no click or key made, as a trigger does: call it
/// before the change, so the page's things are noted where they show. Without
/// [`use_settle`] on the page it does nothing.
pub fn watch() {
    document::eval(WATCH_JS);
}

/// Starts a watch and waits until the page has run it, then returns: a change made after the
/// await is caught even where the script and the page's updates travel separately, as in the
/// app's webview.
pub async fn watched() {
    // The answer only says the script ran; a page without the settling answers too.
    let _ = document::eval(WATCHED_JS).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_carries_its_numbers_and_the_marks() {
        let script = script();
        for placeholder in [
            "__MS__",
            "__WATCH__",
            "__JUMP__",
            "__FAR__",
            "__ENTRANCES__",
            "__KEYS__",
            "__SKIP__",
        ] {
            assert!(!script.contains(placeholder), "{placeholder} is filled");
        }
        assert!(script.contains("const MS = 250, WATCH = 900, JUMP = 40, FAR = 200"));
        assert!(script.contains(r#"KEYS = ["u", "U", "m", "s", "S", "-", "+"]"#));
        assert!(script.contains(&format!("[{TRIGGER}]")));
        assert!(script.contains(&format!("[{SCOPE}]")));
        assert!(
            script.contains(&format!("old.scope.hasAttribute('{NO_COPIES}')")),
            "a scope can opt out of copies"
        );
        assert!(
            script.contains("window.__zwSettleWatch = watch;"),
            "the script hands its watch to settle::watch"
        );
        assert!(WATCH_JS.contains("window.__zwSettleWatch"));
    }

    #[test]
    fn a_card_put_back_in_a_stack_slides_the_strips_under_it() {
        let script = script();
        // A phone's column is about 175 pixels wide.
        let strip = zwipe_ui::deck_cards::columns::STACK_STRIP * 175 / 1000;
        assert!(strip > STRIP_PX && strip < JUMP_PX, "{strip}");
        assert!(script.contains(&format!("STRIP = {STRIP_PX},")), "{script}");
        assert!(
            script.contains(
                "if (off < STRIP || (off < JUMP && !cur.el.closest('.deck-stacks'))) continue;"
            ),
            "only the stacks take the smaller move: {script}"
        );
    }

    #[test]
    fn a_stack_put_on_the_page_is_laid_out_before_it_is_measured() {
        let script = script();
        let changed = script
            .split_once("const changed = (records) => {")
            .and_then(|(_, rest)| rest.split_once("\n  };"))
            .map_or("", |(body, _)| body);
        let laid = changed.find("layOut(records);");
        assert!(
            laid.is_some() && laid < changed.find("check(touched);"),
            "{changed}"
        );
        assert!(
            script.contains("n.style.contentVisibility = 'visible';")
                && script.contains("n.style.contentVisibility = '';"),
            "laid out for the measure, then its own to skip again: {script}"
        );
    }

    #[test]
    fn a_watch_holds_the_page_s_scroll_until_its_last_slide_ends() {
        let script = script();
        let watch = script
            .split_once("const watch = () => {")
            .map_or("", |(_, body)| body);
        assert!(
            watch.trim_start().starts_with("hold();"),
            "the hold comes before the reduced motion check and the snapshot: {watch}"
        );
        let hold = script
            .split_once("const hold = () => {")
            .and_then(|(_, rest)| rest.split_once("\n  };"))
            .map_or("", |(body, _)| body);
        assert!(
            hold.contains("box.style.overflowAnchor = 'none';"),
            "{hold}"
        );
        assert!(
            hold.contains("clearTimeout(release);")
                && hold.contains("box.style.overflowAnchor = '';")
                && hold.contains("}, WATCH + MS);"),
            "each trigger starts the wait over, and the last slide ends before it does: {hold}"
        );
    }

    #[test]
    fn the_reader_s_own_scroll_during_a_watch_carries_the_noted_places_along() {
        let script = script();
        let scrolled = script
            .split_once("document.addEventListener('scroll', (e) => {")
            .and_then(|(_, rest)| rest.split_once("\n  }, true);"))
            .map_or("", |(body, _)| body);
        for part in [
            "const by = holder.scrollTop - tops.get(holder);",
            "tops.set(holder, holder.scrollTop);",
            "ay: old.ay - by, y: old.parent ? old.y : old.y - by",
            "top: top - by",
        ] {
            assert!(scrolled.contains(part), "{part}: {scrolled}");
        }
    }

    #[test]
    fn a_trigger_during_a_running_watch_notes_the_places_afresh() {
        let script = script();
        let watch = script
            .split_once("const watch = () => {")
            .map_or("", |(_, body)| body);
        let (first, _) = watch
            .split_once("if (observer) return;")
            .unwrap_or_default();
        assert!(
            first.contains("if (queued) { const t = queued; queued = null; check(t); }")
                && first.contains("prev = snapshot(null);"),
            "a change still waiting is settled, then every place is noted again: {watch}"
        );
    }

    #[test]
    fn what_was_noted_follows_the_rows_a_fold_pushes() {
        let script = script();
        let follow = script
            .split_once("const follow = () => {")
            .and_then(|(_, rest)| rest.split_once("\n  };"))
            .map_or("", |(body, _)| body);
        assert!(
            follow.contains("following = !!prev && folding();"),
            "only while a row opens or shuts, inside a watch: {follow}"
        );
        assert!(
            follow.contains("if (!queued) prev = snapshot(null);"),
            "a change still waiting for its frame keeps the places it is measured against: {follow}"
        );
        assert!(
            script.contains("    if (!following) follow();\n    if (observer) return;")
                && script
                    .contains("e.propertyName === 'grid-template-rows' && !following) follow();"),
            "from a watch over a moving fold, and from a fold that starts in a watch: {script}"
        );
    }

    #[test]
    fn a_slow_frame_carries_a_slide_no_farther_than_one_frame_does() {
        let script = script();
        let pace = script
            .split_once("const pace = (slides) => {")
            .and_then(|(_, rest)| rest.split_once("\n  };"))
            .map_or("", |(body, _)| body);
        assert!(
            pace.contains("ran += Math.min(now - at, PACE);")
                && pace.contains("slide.pause(); slide.currentTime = ran;"),
            "the slides follow the frames shown, not the clock: {pace}"
        );
        assert!(
            script.contains("slide.play();\n      pace(slides);"),
            "every slide is paced: {script}"
        );
        assert!(script.contains(&format!("PACE = {PACE_MS},")), "{script}");
    }

    #[test]
    fn a_slide_waits_at_its_start_until_a_frame_has_shown_it() {
        let script = script();
        let check = script
            .split_once("const check = (touched) => {")
            .and_then(|(_, rest)| rest.split_once("\n  };"))
            .map_or("", |(body, _)| body);
        let made = check.find("const slide = cur.el.animate(");
        let held = check.find("slide.pause();");
        let run = check.find(
            "requestAnimationFrame(() => requestAnimationFrame(() => {\n      for (const slide of slides) slide.play();",
        );
        assert!(
            made.is_some() && made < held && held < run,
            "made, held at its start, then run two frames on: {check}"
        );
    }

    /// The body of the script's `ghost`, the copy a gone thing leaves.
    fn ghost_body(script: &str) -> &str {
        script
            .split_once("const ghost = (old, timing, base) => {")
            .and_then(|(_, rest)| rest.split_once("\n  };"))
            .map_or("", |(body, _)| body)
    }

    #[test]
    fn a_ghost_stays_in_its_scope_s_stacking_never_over_the_nav_or_a_drawer() {
        let script = script();
        let body = ghost_body(&script);
        assert!(
            body.contains("old.scope.appendChild(copy);"),
            "the copy goes back into the scope it left, so it scrolls and stacks with the page: {body}"
        );
        assert!(
            body.contains("position: 'absolute', left: (old.rect.left - base.left) + 'px', top: (old.rect.top - base.top) + 'px',"),
            "at its old spot within its new containing box: {body}"
        );
        assert!(
            !body.contains("position: 'fixed'") && !body.contains("zIndex"),
            "no fixed layer and no z-index lifting it over the nav or a drawer: {body}"
        );
    }

    #[test]
    fn a_ghost_takes_the_check_s_timing_and_reads_no_style() {
        let script = script();
        let body = ghost_body(&script);
        assert!(!body.is_empty(), "the script has its ghost");
        assert!(
            !body.contains("getComputedStyle") && !body.contains("ease()"),
            "a copy just added to the page and a style read after it restyle the page once per copy: {body}"
        );
        assert!(
            body.contains("copy.animate([{ opacity: 1 }, { opacity: 0 }], timing)"),
            "{body}"
        );
        assert_eq!(
            script.matches("ease()").count(),
            1,
            "the easing is read once per check, into its timing"
        );
    }

    #[test]
    fn a_group_whose_cards_all_still_show_leaves_no_copy() {
        let script = script();
        assert!(
            script.contains("if (!(old.parent && goneSet.has(old.parent)) && !scattered(key)) {"),
            "only a gone thing whose contents left with it is copied"
        );
        assert!(
            script.contains("if (o.parent !== key) continue;")
                && script.contains("if (!now.has(k)) return false;"),
            "scattered asks whether every keyed thing inside still shows"
        );
    }
}
