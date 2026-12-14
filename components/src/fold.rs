//! The fold under a long chart: the rows past the first few ease open from a
//! Show more chip and shut again from Show less. Shared by the deck charts so
//! the app and the shared deck page fold the same way.

use dioxus::prelude::*;

/// How many rows a chart shows before the rest fold away.
pub const FOLD_AT: usize = 6;

/// The Show more chip's text while the fold is shut.
pub const SEE_MORE: &str = "Show more";

/// The Show more chip's text while the fold is open.
pub const SEE_LESS: &str = "Show less";

/// `items` split at `fold_at`: the rows always shown, then the rows behind
/// the fold, `None` when nothing needs folding. With `fold_at` rows or fewer
/// everything is shown and there is no fold.
pub fn fold_split<T>(items: &[T], fold_at: usize) -> (&[T], Option<&[T]>) {
    if items.len() <= fold_at {
        return (items, None);
    }
    let (shown, rest) = items.split_at(fold_at);
    (shown, Some(rest))
}

/// The folding wrapper: `.chart-fold`, eased between shut and open with the
/// grid-rows 0fr to 1fr transition in `magic.css`. Mount it shut with its
/// content inside so opening is a class change the transition can ease.
/// Shut, it is inert.
///
/// Inside a grid of chart rows, `subgrid` makes the fold and its inner span
/// and share the grid's columns, so the rows behind it line up with the rows
/// before it and size the columns while shut.
///
/// The fold's height eases from a script ([`FOLD_JS`]) rather than the rows' transition, since
/// the iOS web view drew a subgrid fold's rows at full height in one frame, and a shut needs the
/// page's scroll moved in step.
#[component]
pub fn Fold(open: bool, #[props(default)] subgrid: bool, children: Element) -> Element {
    let class = match (open, subgrid) {
        (true, true) => "chart-fold open subgrid",
        (true, false) => "chart-fold open",
        (false, true) => "chart-fold subgrid",
        (false, false) => "chart-fold",
    };
    // A shut fold is inert, as every fold is: Tab and screen readers pass
    // over its rows, and its charts' entrance waits for it to open.
    rsx! {
        div {
            class,
            inert: (!open).then_some(true),
            onmounted: move |_| {
                document::eval(FOLD_JS);
            },
            div { class: "chart-fold-inner", {children} }
        }
    }
}

/// Eases every chart fold between its shut and open heights, installed once per page as
/// `window.__zwipeFold`, which takes in every fold it has not met and runs as each mounts. Each
/// fold's rows switch at once in the stylesheet; as its `open` class changes, the script runs the
/// fold's height from the old value to the new over 250 ms, the same ease as the other folds, and
/// holds the rows open while a shutting fold closes over them. A fold shut with its Show less
/// key on screen keeps the key still as it closes, as far as the page can scroll. Under
/// `prefers-reduced-motion` it leaves the switch instant.
const FOLD_JS: &str = r"if (!window.__zwipeFold) {
  const MS = 250, heights = new WeakMap(), shutting = new WeakMap();
  // CSS's ease, cubic-bezier(0.25, 0.1, 0.25, 1), solved for x by Newton's method.
  const ease = (x) => {
    const bez = (t, a, b) => 3 * a * t * (1 - t) ** 2 + 3 * b * t * t * (1 - t) + t ** 3;
    let t = x;
    for (let i = 0; i < 8; i++) {
      const dx = 3 * 0.25 * (1 - t) ** 2 + 6 * (0.25 - 0.25) * t * (1 - t) + 3 * (1 - 0.25) * t * t;
      t -= (bez(t, 0.25, 0.25) - x) / (dx || 1);
      t = Math.min(1, Math.max(0, t));
    }
    return bez(t, 0.1, 1);
  };
  const scroller = (el) => {
    for (let p = el.parentElement; p; p = p.parentElement) {
      const y = getComputedStyle(p).overflowY;
      if ((y === 'auto' || y === 'scroll') && p.scrollHeight > p.clientHeight) return p;
    }
    return document.scrollingElement;
  };
  // A fold's Show more key comes right after it, or after the chart grid a subgrid fold sits in.
  const keyOf = (el) => [el.nextElementSibling, el.parentElement?.nextElementSibling].find((k) => k?.matches('.chart-see-more')) ?? null;
  const foldOf = (key) => {
    const before = key.previousElementSibling;
    if (before?.matches('.chart-fold.open')) return before;
    return before?.querySelector(':scope > .chart-fold.subgrid.open') ?? null;
  };
  // Holds a fold at height `h` with its rows at their open height `full` inside.
  const pin = (el, h, full) => {
    el.style.height = h + 'px';
    el.style.overflow = 'hidden';
    const inner = el.querySelector(':scope > .chart-fold-inner');
    if (inner) inner.style.minHeight = full + 'px';
  };
  const unpin = (el) => {
    el.style.height = el.style.overflow = '';
    const inner = el.querySelector(':scope > .chart-fold-inner');
    if (inner) inner.style.minHeight = '';
  };
  // Pressing Show less pins the open fold at its height before the page changes, so the rows
  // never lay out shut and clamp the scroll before the fold starts to close.
  document.addEventListener('click', (e) => {
    const key = e.target instanceof Element ? e.target.closest('.chart-see-more') : null;
    const el = key && foldOf(key);
    if (!el || shutting.has(el)) return;
    const h = heights.get(el) || el.getBoundingClientRect().height;
    pin(el, h, h);
  }, true);
  // Closes a fold from `from` to nothing on its own clock. While its Show less key is on screen,
  // the page scrolls up by what the fold loses in the same frame, so the key stays under the
  // finger and the reader keeps their place; the browser's own scroll anchoring is off
  // meanwhile, so it does not move the page a second time.
  const shut = (el, from, full) => {
    pin(el, from, full);
    const key = keyOf(el), box = scroller(el);
    const view = box === document.scrollingElement ? { top: 0, bottom: innerHeight } : box.getBoundingClientRect();
    const at = key?.getBoundingClientRect().top ?? -1;
    const keep = box.scrollTop > 0 && at >= view.top && at < view.bottom;
    if (keep) box.style.overflowAnchor = 'none';
    const y0 = box.scrollTop, t0 = performance.now(), still = matchMedia('(prefers-reduced-motion: reduce)').matches;
    const run = { done: false, full };
    shutting.set(el, run);
    const frame = (now) => {
      if (run.done) {
        if (keep) box.style.overflowAnchor = '';
        return;
      }
      const p = still ? 1 : Math.min(1, (now - t0) / MS), h = from * (1 - ease(p));
      el.style.height = h + 'px';
      if (keep) box.scrollTop = y0 - (from - h);
      if (p < 1) { requestAnimationFrame(frame); return; }
      run.done = true;
      shutting.delete(el);
      unpin(el);
      if (keep) box.style.overflowAnchor = '';
    };
    requestAnimationFrame(frame);
  };
  const watch = new MutationObserver((records) => {
    for (const r of records) {
      const el = r.target;
      if (!(el instanceof HTMLElement) || !el.matches('.chart-fold')) continue;
      const open = el.classList.contains('open'), run = shutting.get(el);
      const from = run ? parseFloat(el.style.height) || 0 : heights.get(el) ?? 0;
      const full = run ? run.full : from;
      if (run) { run.done = true; shutting.delete(el); }
      for (const a of el.getAnimations()) if (a.id === 'fold') a.cancel();
      if (!open) {
        heights.set(el, 0);
        if (from) shut(el, from, full); else unpin(el);
        continue;
      }
      unpin(el);
      const to = el.getBoundingClientRect().height;
      heights.set(el, to);
      if (from === to || matchMedia('(prefers-reduced-motion: reduce)').matches) continue;
      el.animate([{ height: from + 'px', overflow: 'hidden' }, { height: to + 'px', overflow: 'hidden' }], { duration: MS, easing: 'ease', id: 'fold' });
    }
  });
  const seen = new WeakSet();
  window.__zwipeFold = () => {
    for (const el of document.querySelectorAll('.chart-fold')) {
      if (seen.has(el)) continue;
      seen.add(el);
      heights.set(el, el.classList.contains('open') ? el.getBoundingClientRect().height : 0);
      watch.observe(el, { attributes: true, attributeFilter: ['class'] });
    }
  };
}
window.__zwipeFold();";

/// The chip under a folded chart: a centered `btn-action` reading Show more
/// while the fold is shut and Show less while it is open.
#[component]
pub fn SeeMore(open: bool, on_toggle: Callback<()>) -> Element {
    let text = if open { SEE_LESS } else { SEE_MORE };
    rsx! {
        div { class: "chart-see-more",
            button {
                class: "btn-action",
                onclick: move |evt| {
                    evt.stop_propagation();
                    on_toggle.call(());
                },
                "{text}"
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_or_fewer_rows_do_not_fold() {
        let six = [1, 2, 3, 4, 5, 6];
        assert_eq!(fold_split(&six, FOLD_AT), (&six[..], None));
        let none: [i32; 0] = [];
        assert_eq!(fold_split(&none, FOLD_AT), (&none[..], None));
    }

    #[test]
    fn a_seventh_row_folds_alone() {
        let seven = [1, 2, 3, 4, 5, 6, 7];
        assert_eq!(
            fold_split(&seven, FOLD_AT),
            (&seven[..6], Some(&seven[6..])),
            "the first six show, the seventh is behind the fold"
        );
    }
}
