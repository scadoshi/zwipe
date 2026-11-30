//! A tap stack's push, drawn with transforms.
//!
//! In tap mode a revealed card pushes the cards after it down in the layout
//! ([`stacks::tucked_pushed`](zwipe_ui::deck_cards::stacks::tucked_pushed)), and the stacks
//! under it in its column and whatever follows the stacks move down with it. The tuck margin
//! changes in one frame, so the page lays out once. In the same task, before the browser paints,
//! everything that moved is put back where it showed with `translate` and eased home over the
//! stack's move (`--card-stack-move` on `--card-stack-ease`). Every frame of the push is a
//! compositor move, so a phone never lays out the page under a stack frame by frame. Shutting a
//! card runs the same way in reverse, and a reveal that changes while a push still runs starts
//! from where each card shows. Nothing eases under `prefers-reduced-motion`.

use dioxus::prelude::*;

/// The push, installed once per page.
///
/// Each element's place is its top less its box's (the stack for its cards, the column for its
/// stacks, the stacks' parent for what follows them), leaving out a push still running on it, so
/// a box moving under it changes nothing. Places are remembered a frame after any change inside
/// the stacks or a resize, and a tuck changing compares against them.
const PUSH_JS: &str = r"
(() => {
  if (window.__zwStackPush) return;
  window.__zwStackPush = true;
  const reduce = () => window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  // Every element a push moves, with the box its place is measured from.
  const moved = () => {
    const out = [];
    for (const stack of document.querySelectorAll('.card-stack.tap')) {
      for (const slot of stack.querySelectorAll(':scope > .card-stack-slot')) out.push([slot, stack]);
    }
    for (const stacks of document.querySelectorAll('.deck-stacks-touch')) {
      for (const column of stacks.querySelectorAll(':scope > .deck-stacks-column')) {
        for (const deck of column.querySelectorAll(':scope > .deck-stack')) out.push([deck, column]);
      }
      const parent = stacks.parentElement;
      for (let next = stacks.nextElementSibling; parent && next; next = next.nextElementSibling) out.push([next, parent]);
    }
    return out;
  };
  // The vertical offset a running push puts on an element.
  const lift = (el) => {
    const parts = (getComputedStyle(el).translate || 'none').split(' ');
    return parts.length > 1 ? parseFloat(parts[1]) || 0 : 0;
  };
  const place = (el, box) => el.getBoundingClientRect().top - box.getBoundingClientRect().top - lift(el);
  let last = new WeakMap();
  const runs = new WeakMap();
  const remember = () => {
    const next = new WeakMap();
    for (const [el, box] of moved()) next.set(el, place(el, box));
    last = next;
  };
  let pending = false;
  const later = () => {
    if (pending) return;
    pending = true;
    requestAnimationFrame(() => { pending = false; remember(); });
  };
  const timing = () => {
    const slot = document.querySelector('.card-stack.tap > .card-stack-slot');
    const style = getComputedStyle(slot || document.documentElement);
    const move = style.getPropertyValue('--card-stack-move').trim();
    const ms = move.endsWith('ms') ? parseFloat(move) : parseFloat(move) * 1000;
    return { duration: ms > 0 ? ms : 500, easing: style.getPropertyValue('--card-stack-ease').trim() || 'ease' };
  };
  // A settle slide started in this same frame, before the push saw the change.
  const fresh = (a) => a.id !== 'stack-push' && a.effect && a.effect.composite === 'add' && !(a.currentTime > 0);
  const push = () => {
    const items = moved();
    for (const [el] of items) for (const a of el.getAnimations()) if (fresh(a)) a.cancel();
    // Where each one shows now, a push still running included, before it stops.
    const shown = items.map(([el]) => (last.has(el) ? last.get(el) + lift(el) : null));
    for (const [el] of items) {
      const run = runs.get(el);
      if (run) { run.cancel(); runs.delete(el); }
    }
    const still = reduce();
    const ease = timing();
    const next = new WeakMap();
    items.forEach(([el, box], i) => {
      const now = place(el, box);
      next.set(el, now);
      const from = shown[i];
      if (still || from === null || Math.abs(from - now) < 0.5) return;
      const run = el.animate([{ translate: `0 ${from - now}px` }, { translate: '0 0' }], { ...ease, id: 'stack-push' });
      runs.set(el, run);
      run.onfinish = () => { if (runs.get(el) === run) runs.delete(el); };
    });
    last = next;
  };
  const tucks = (m) => {
    const el = m.target;
    if (m.type !== 'attributes' || !(el instanceof Element) || !el.classList.contains('card-stack-slot')) return false;
    if (!el.closest('.card-stack.tap')) return false;
    return (m.oldValue || '').split(' ').includes('tucked') !== el.classList.contains('tucked');
  };
  const inStacks = (m) => m.target instanceof Element && (m.target.closest('.deck-stacks') || [...m.addedNodes].some((n) => n instanceof Element && (n.matches('.deck-stacks') || n.querySelector('.deck-stacks'))));
  new MutationObserver((list) => {
    if (list.some(tucks)) push();
    else if (list.some(inStacks)) later();
  }).observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ['class'], attributeOldValue: true });
  window.addEventListener('resize', later);
  later();
})();
";

/// Installs the push on the page; a page that has it already keeps it.
pub(crate) fn use_stack_push() {
    use_hook(|| {
        document::eval(PUSH_JS);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The kit's Magic sheet, where the stacks' rules live.
    const MAGIC_CSS: &str = include_str!("../assets/magic.css");

    #[test]
    fn the_push_moves_only_translate_on_the_stack_s_own_move() {
        assert!(
            PUSH_JS.contains("el.animate([{ translate: `0 ${from - now}px` }, { translate: '0 0' }], { ...ease, id: 'stack-push' })"),
            "eases home with translate, a compositor move: {PUSH_JS}"
        );
        for var in ["--card-stack-move", "--card-stack-ease"] {
            assert!(PUSH_JS.contains(var), "takes the stack's {var}");
        }
        assert!(
            PUSH_JS.contains("prefers-reduced-motion: reduce"),
            "nothing eases under reduced motion"
        );
    }

    #[test]
    fn the_stacks_under_a_card_and_what_follows_them_move_with_it() {
        for part in [
            ":scope > .card-stack-slot",
            ":scope > .deck-stacks-column",
            ":scope > .deck-stack",
            "stacks.nextElementSibling",
        ] {
            assert!(PUSH_JS.contains(part), "{part} in {PUSH_JS}");
        }
    }

    #[test]
    fn the_push_and_the_page_s_settle_never_both_move_a_card() {
        assert!(PUSH_JS.contains("if (fresh(a)) a.cancel();"), "{PUSH_JS}");
        assert!(
            include_str!("settle.rs").contains(
                "if (cur.el.getAnimations().some((a) => a.id === 'stack-push')) continue;"
            ),
            "settle leaves a pushed card to the push"
        );
    }

    #[test]
    fn a_push_still_running_is_stopped_where_it_shows() {
        assert!(
            PUSH_JS.contains("last.get(el) + lift(el)"),
            "a new push starts from where each card shows: {PUSH_JS}"
        );
        assert!(PUSH_JS.contains("run.cancel();"), "{PUSH_JS}");
    }

    #[test]
    fn a_tap_stack_s_tuck_never_transitions_its_margin() {
        for rule in MAGIC_CSS.split('}') {
            let Some((selector, body)) = rule.split_once('{') else {
                continue;
            };
            if selector.contains(".card-stack-slot") {
                assert!(
                    !body.contains("margin-top var("),
                    "a transitioned margin lays out the page every frame: {}",
                    selector.trim()
                );
            }
        }
    }
}
