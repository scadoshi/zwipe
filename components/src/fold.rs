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
/// A subgrid fold eases its height from a script ([`SUBGRID_FOLD_JS`]) instead, since the iOS web view
/// drew its grid rows at full height in one frame.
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
                if subgrid {
                    document::eval(SUBGRID_FOLD_JS);
                }
            },
            div { class: "chart-fold-inner", {children} }
        }
    }
}

/// Eases every subgrid fold between its shut and open heights, installed once per page as
/// `window.__zwipeSubgridFold`, which takes in every fold it has not met and runs as each mounts. Each
/// fold's rows switch at once in the stylesheet; as its `open` class changes, the script runs the
/// fold's height from the old value to the new over 250 ms, the same ease as the other folds, and
/// holds the rows open while a shutting fold closes over them. A fold shut while its top is
/// scrolled out of view keeps its Show less key still on screen as it closes. Under
/// `prefers-reduced-motion` it leaves the switch instant.
const SUBGRID_FOLD_JS: &str = r"if (!window.__zwipeSubgridFold) {
  const MS = 250, heights = new WeakMap();
  const scroller = (el) => {
    for (let p = el.parentElement; p; p = p.parentElement) {
      const y = getComputedStyle(p).overflowY;
      if ((y === 'auto' || y === 'scroll') && p.scrollHeight > p.clientHeight) return p;
    }
    return document.scrollingElement;
  };
  // Where the key stood as it was pressed, before the page could lay out short and clamp its
  // scroll.
  let pressed = null;
  document.addEventListener('click', (e) => {
    const key = e.target instanceof Element ? e.target.closest('.chart-see-more') : null;
    pressed = key ? { key, top: key.getBoundingClientRect().top } : null;
  }, true);
  // A fold shut from inside its rows, its top above the view, keeps its Show less key where it
  // is on screen while the rows close above it, so the reader keeps their place.
  const hold = (el, run) => {
    const grid = el.parentElement, key = grid?.nextElementSibling;
    if (!key || !key.matches('.chart-see-more')) return;
    const box = scroller(el), view = box === document.scrollingElement ? 0 : box.getBoundingClientRect().top;
    if (el.getBoundingClientRect().top >= view) return;
    const at = pressed?.key === key ? pressed.top : key.getBoundingClientRect().top;
    pressed = null;
    let going = true;
    const end = () => { going = false; requestAnimationFrame(step); };
    run.finished.then(end, () => { going = false; });
    const step = () => {
      const drift = key.getBoundingClientRect().top - at;
      if (drift) box.scrollTop += drift;
      if (going) requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  };
  const watch = new MutationObserver((records) => {
    for (const r of records) {
      const el = r.target;
      if (!(el instanceof HTMLElement) || !el.matches('.chart-fold.subgrid')) continue;
      const inner = el.querySelector(':scope > .chart-fold-inner');
      const from = heights.get(el) ?? 0;
      for (const a of el.getAnimations().concat(inner ? inner.getAnimations() : [])) if (a.id === 'fold') a.cancel();
      const open = el.classList.contains('open');
      // Shutting, nothing is measured before the animation holds the old height, so the page
      // never lays out short and drops its scroll to the end. Under reduced motion the fold
      // shuts after one frame, still holding its key in place.
      const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
      const timing = { duration: still ? 1 : MS, easing: 'ease', id: 'fold' };
      if (!open) {
        heights.set(el, 0);
        if (!from) continue;
        const run = el.animate([{ height: from + 'px', overflow: 'hidden' }, { height: '0px', overflow: 'hidden' }], timing);
        if (inner) inner.animate([{ minHeight: from + 'px' }, { minHeight: from + 'px' }], timing);
        hold(el, run);
        continue;
      }
      const to = el.getBoundingClientRect().height;
      heights.set(el, to);
      if (from === to || still) continue;
      el.animate([{ height: from + 'px', overflow: 'hidden' }, { height: to + 'px', overflow: 'hidden' }], timing);
    }
  });
  const seen = new WeakSet();
  window.__zwipeSubgridFold = () => {
    for (const el of document.querySelectorAll('.chart-fold.subgrid')) {
      if (seen.has(el)) continue;
      seen.add(el);
      heights.set(el, el.classList.contains('open') ? el.getBoundingClientRect().height : 0);
      watch.observe(el, { attributes: true, attributeFilter: ['class'] });
    }
  };
}
window.__zwipeSubgridFold();";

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
