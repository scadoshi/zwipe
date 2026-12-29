//! The one look for a list of name matches: raised buttons in a pane that pops out over the page
//! under its field and shifts nothing. Quick add, the filter's pickers (Set, Artist, Type and the
//! rest) and the header search draw their matches with it, on the web and in the app.
//!
//! The host places the pane: it sits under the nearest positioned box, as wide as it, so a host
//! marks the box around its field `position: relative` (or the pane's own class places it). A
//! press in the pane keeps the focus in the field, so the pane stays open while a match is picked.

use dioxus::prelude::*;

/// The keyframes a `match-pane-leaving` pane runs as it eases away, whose end it reports.
const PANE_OUT_ANIMATION: &str = "match-pane-out";

/// How far apart the matches ease in, in milliseconds.
const STAGGER_MS: usize = 40;

/// The keys on a focused match, and the pane's side of its field, installed once per page: ↓ in
/// the field or on its × lands on the first match, ↓ and ↑ on a match move to the next and
/// previous match (↑ from the first goes back to the field), and Escape goes back to the field and hands it
/// the Escape, so the host's own Escape closes the pane; the field keeps the focus. Enter presses
/// the focused match as any button's does. The listener runs on the window in the capture phase,
/// ahead of the page's own keys, and the keys it answers go no further.
const KEYS_JS: &str = r"(() => {
  if (window.__zwipeMatchKeys) return;
  window.__zwipeMatchKeys = true;
  window.addEventListener('keydown', (e) => {
    const at = document.activeElement;
    if (e.key === 'ArrowDown' && at instanceof Element && !at.matches('.match-btn') && at.matches('input, textarea, button') && !(e.ctrlKey || e.metaKey || e.altKey || e.shiftKey)) {
      for (let up = at.parentElement, depth = 0; up && depth < 4; up = up.parentElement, depth += 1) {
        const first = up.querySelector(':is(.match-pane-list, .card-search-results) > .match-btn');
        if (!first) continue;
        if (up.querySelectorAll('input, textarea').length !== 1 || !up.querySelector('input, textarea')) return;
        e.preventDefault();
        e.stopImmediatePropagation();
        first.focus();
        first.scrollIntoView({ block: 'nearest' });
        return;
      }
      return;
    }
    if (!(at instanceof Element) || !at.matches('.match-btn')) return;
    if (!['ArrowDown', 'ArrowUp', 'Escape'].includes(e.key) || e.ctrlKey || e.metaKey || e.altKey) return;
    const pane = at.parentElement;
    let field = null;
    for (let up = pane.parentElement; up && !field; up = up.parentElement) field = up.querySelector('input, textarea');
    e.preventDefault();
    e.stopImmediatePropagation();
    if (e.key === 'Escape') {
      if (!field) return;
      field.focus();
      field.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', code: 'Escape', bubbles: true, cancelable: true }));
      setTimeout(() => { if (field.isConnected && document.activeElement !== field) field.focus(); }, 0);
      return;
    }
    const all = [...pane.querySelectorAll(':scope > .match-btn')];
    const i = all.indexOf(at);
    const next = e.key === 'ArrowDown' ? all[i + 1] : i > 0 ? all[i - 1] : field;
    if (next) { next.focus(); if (next !== field) next.scrollIntoView({ block: 'nearest' }); }
  }, true);
  // A pane stays inside the screen. One that would run under the on-screen keyboard (the visual
  // viewport's foot) opens above its field instead when there is more room above, up to the edge
  // of the box that scrolls the field or the status bar, which the pane's scroll margin measures. Where neither side holds it, it takes the room there is, a
  // match's height at least, and its list scrolls inside it.
  const view = window.visualViewport;
  const GAP = 4, LEAST = 60;
  // The top of what shows, in the coordinates the panes are measured in. Not `offsetTop`: when
  // iOS moves the whole window for the keyboard, they have moved with it already.
  const shownTop = () => view.pageTop - window.scrollY;
  const ceiling = (pane, host) => {
    const top = shownTop() + (parseFloat(getComputedStyle(pane).scrollMarginTop) || 0);
    for (let up = host.parentElement; up; up = up.parentElement)
      if (/auto|scroll/.test(getComputedStyle(up).overflowY)) return Math.max(top, up.getBoundingClientRect().top);
    return top;
  };
  const place = () => {
    for (const pane of document.querySelectorAll('.match-pane')) {
      const list = pane.firstElementChild, at = list ? list.scrollTop : 0;
      pane.classList.remove('match-pane-up');
      pane.style.maxHeight = '';
      const host = pane.offsetParent;
      if (!view || !host) continue;
      const r = pane.getBoundingClientRect();
      const under = shownTop() + view.height - GAP - r.top;
      if (r.height <= under) continue;
      const box = host.getBoundingClientRect().top;
      const over = box - ceiling(pane, host) - 2 * GAP;
      if (over > under) pane.classList.add('match-pane-up');
      pane.style.maxHeight = Math.max(LEAST, over, under) + 'px';
      if (list) list.scrollTop = at;
    }
  };
  let queued = false;
  const later = () => { if (queued) return; queued = true; requestAnimationFrame(() => { queued = false; place(); }); };
  new MutationObserver((records) => {
    for (const r of records) for (const n of r.addedNodes) if (n instanceof Element && (n.matches('.match-pane, .match-btn') || n.querySelector('.match-pane'))) { later(); return; }
  }).observe(document.body, { childList: true, subtree: true });
  if (view) { view.addEventListener('resize', later); view.addEventListener('scroll', later); }
  document.addEventListener('scroll', (e) => { if (!(e.target instanceof Element && e.target.closest('.match-pane')) && document.querySelector('.match-pane')) later(); }, { capture: true, passive: true });
})();";

/// The pane the matches float in. `class` names the host's place for it; `on_focus_out` hears
/// the focus leave a match in it, for a host that closes the pane once the focus is gone;
/// `on_left` hears the pane's ease away end, for a host that eases it out
/// (`match-pane-leaving`) before it drops it. The
/// pane holds the place, the corners and the shadow and clips to its corners; the list inside it
/// scrolls, its scrollbar inset from the corners, and fades at an edge with more past it.
#[component]
pub fn MatchPane(
    #[props(default)] class: &'static str,
    #[props(default)] on_focus_out: Option<EventHandler<()>>,
    #[props(default)] on_left: Option<EventHandler<()>>,
    children: Element,
) -> Element {
    use_hook(|| {
        document::eval(KEYS_JS);
    });
    rsx! {
        div {
            class: "match-pane {class}",
            onmousedown: move |e| e.prevent_default(),
            onfocusout: move |_| {
                if let Some(handler) = on_focus_out {
                    handler.call(());
                }
            },
            onanimationend: move |e| {
                if e.animation_name() == PANE_OUT_ANIMATION
                    && let Some(handler) = on_left
                {
                    handler.call(());
                }
            },
            div { class: "match-pane-list scroll-fade-y", {children} }
        }
    }
}

/// One match, a raised button named `label`: `lit` while the arrow keys point at it (Enter picks
/// it), `picked` while the field holds it. `index` staggers its entrance after the ones before it.
#[component]
pub fn MatchButton(
    label: String,
    #[props(default)] lit: bool,
    #[props(default)] picked: bool,
    #[props(default)] index: usize,
    on_pick: EventHandler<()>,
) -> Element {
    let class = match (picked, lit) {
        (true, true) => "btn-action match-btn picked lit",
        (true, false) => "btn-action match-btn picked",
        (false, true) => "btn-action match-btn lit",
        (false, false) => "btn-action match-btn",
    };
    let delay = index.saturating_mul(STAGGER_MS);
    use_hook(|| {
        document::eval(KEYS_JS);
    });
    rsx! {
        button {
            r#type: "button",
            class,
            "aria-pressed": picked.then_some("true"),
            style: "animation-delay: {delay}ms;",
            onmousedown: move |e| e.prevent_default(),
            onclick: move |_| on_pick.call(()),
            "{label}"
        }
    }
}

/// A line in the pane that is no match, such as No results: muted text, not a button.
#[component]
pub fn MatchNote(children: Element) -> Element {
    rsx! {
        p { class: "match-note", {children} }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pane_with_no_room_on_either_side_shortens_to_the_wider_one() {
        for part in [
            "if (r.height <= under) continue;",
            "if (over > under) pane.classList.add('match-pane-up');",
            "pane.style.maxHeight = Math.max(LEAST, over, under) + 'px';",
            "getComputedStyle(pane).scrollMarginTop",
        ] {
            assert!(KEYS_JS.contains(part), "{part}");
        }
        assert!(
            crate::FILTER_CSS.contains("scroll-margin-top: env(safe-area-inset-top, 0px);"),
            "the pane measures the status bar"
        );
    }

    /// On iOS both `scrollY` and `offsetTop` read the move of the window (208 on a phone of 844),
    /// and a pane at 264 to 494 over a keyboard at 475 read as clear of it.
    #[test]
    fn a_pane_counts_the_window_s_own_move_once() {
        assert!(KEYS_JS.contains("const shownTop = () => view.pageTop - window.scrollY;"));
        assert!(!KEYS_JS.contains("view.offsetTop"));
        assert_eq!(
            KEYS_JS.matches("shownTop() + ").count(),
            2,
            "its top and its foot"
        );
    }

    #[test]
    fn a_match_is_a_button_and_a_note_is_not() {
        fn app() -> Element {
            rsx! {
                MatchPane {
                    MatchButton { label: "Foundations", lit: true, index: 1, on_pick: |()| {} }
                    MatchNote { "No results" }
                }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains(r#"<button type="button" class="btn-action match-btn lit""#),
            "{html}"
        );
        assert!(html.contains("animation-delay: 40ms;"), "{html}");
        assert!(
            html.contains(r#"<p class="match-note">No results</p>"#),
            "{html}"
        );
    }
}
