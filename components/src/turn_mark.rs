//! A card marked while it turns: every two-sided card (`.two-sided`, its `transform`) and every
//! flip card's in-place box (`.flip-spin`, its `rotate`) wears `turning` from the start of its
//! turn to its end, so the flat layers beside it can step aside for the spin: the foil sheen
//! next to the turning card, and a leaning card's shine (magic.css). A turn whose end never comes
//! (its card redrawn mid turn) unmarks after `HOLD` ms.

use dioxus::prelude::*;

/// The marker, installed once per page.
const TURN_JS: &str = r"if (!window.__zwipeTurnMark) {
  window.__zwipeTurnMark = true;
  const HOLD = 1200;
  const turns = (e) => e.target instanceof Element
    && ((e.propertyName === 'transform' && e.target.classList.contains('two-sided'))
      || (e.propertyName === 'rotate' && e.target.classList.contains('flip-spin')));
  const ends = new WeakMap();
  const unmark = (el) => { el.classList.remove('turning'); clearTimeout(ends.get(el)); ends.delete(el); };
  document.addEventListener('transitionrun', (e) => {
    if (!turns(e)) return;
    const el = e.target;
    el.classList.add('turning');
    clearTimeout(ends.get(el));
    ends.set(el, setTimeout(() => unmark(el), HOLD));
  }, { passive: true });
  for (const type of ['transitionend', 'transitioncancel']) {
    document.addEventListener(type, (e) => { if (turns(e)) unmark(e.target); }, { passive: true });
  }
}";

/// Installs the turn marker (`TURN_JS`) on the page, once, for a host that draws a card that can
/// turn.
pub(crate) fn use_turn_mark() {
    use_hook(|| {
        document::eval(TURN_JS);
    });
}

#[cfg(test)]
mod tests {
    use zwipe_ui::card::turn::UPSIDE_CLASS;

    use super::*;

    /// Both kinds of turn are marked: a two-sided card's spin and a flip card's half turn.
    #[test]
    fn both_kinds_of_turn_are_marked_from_start_to_end() {
        assert!(TURN_JS.contains(
            "e.propertyName === 'transform' && e.target.classList.contains('two-sided')"
        ));
        assert!(TURN_JS.contains(&format!(
            "e.propertyName === 'rotate' && e.target.classList.contains('{UPSIDE_CLASS}')"
        )));
        assert!(TURN_JS.contains("document.addEventListener('transitionrun'"));
        assert!(TURN_JS.contains("for (const type of ['transitionend', 'transitioncancel'])"));
    }

    /// A turn that never ends still unmarks, so no layer stays hidden.
    #[test]
    fn a_turn_that_never_ends_unmarks_on_its_own() {
        assert!(TURN_JS.contains("setTimeout(() => unmark(el), HOLD)"));
    }
}
