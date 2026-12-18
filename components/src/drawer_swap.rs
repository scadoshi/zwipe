//! The card details crossfading when they show another card or another face.
//!
//! A click on an element that opens a card's details (`data-swap="card"`:
//! a stack card, a featured card, an unpriced card's chip) or on a Flip or
//! Meld button, or a key, copies
//! what the card details show as they show it: an open card details
//! drawer's title bar and content, each open card row's art and detail
//! (only its detail on a flip or meld, whose art turns in place), the
//! thumbnail of the collapsed row under the pointer or the keyboard, a
//! details pane's head and body beside the card, each printing an open
//! Printings sheet shows, and each card image in view (a swipe card, a
//! featured card, a stock card's text), whose copy holds until the new face's
//! image has loaded so the card never dips to empty. If one then shows another card (a drawer's title changes) or
//! another face (a face marker, `data-face`, changes: a flip, or a meld
//! half melding), the copies are laid over it in the same task, before the
//! browser paints the change, and fade out over `SWAP_MS` while the new
//! face fades in. Nothing runs under `prefers-reduced-motion`, and details
//! that kept their card and face drop the copies unseen. A held key's
//! repeats swap at once, dropping any fade still running. The deck page's
//! stack card images have no copies, so they swap at once.

use dioxus::prelude::*;

/// How long the old card takes to fade out and the new one in, in
/// milliseconds.
pub(crate) const SWAP_MS: u32 = 200;

/// The crossfade, installed once per page.
const SWAP_JS: &str = r"
(() => {
  if (window.__zwDrawerSwap) return;
  window.__zwDrawerSwap = true;
  const MS = __MS__;
  const reduce = () => window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const openDrawer = () => document.querySelector('.bottom-sheet.show.card-details-drawer');
  const titleOf = (sheet) => (sheet.querySelector('.sheet-title') || { textContent: '' }).textContent;
  // The face shown: every face marker inside, in order.
  const faceOf = (el) => [...el.querySelectorAll('[data-face]')].map((m) => m.getAttribute('data-face')).join(' ');
  const DRAWER_PARTS = ':scope > .sheet-header, :scope > .sheet-content';
  const ROW_PARTS = ':scope > .card-row-compact > .card-row-art, :scope > .card-row-collapse > .card-row-collapse-inner';
  // A flip or meld turns the row's art in place, so only its detail crossfades then.
  const ROW_FACE_PARTS = ':scope > .card-row-collapse > .card-row-collapse-inner';
  const openRows = () => [...document.querySelectorAll('.card-row.expanded')].filter((row) => row.getClientRects().length > 0);
  // A collapsed row shows only its thumbnail turn: the row under the pointer or holding the
  // keyboard's focus, the one a key or a tap acts on, which changes when its thumbnail does.
  const COLLAPSED_PARTS = ':scope > .card-row-compact > .card-row-art';
  const artOf = (row) => { const art = row.querySelector(COLLAPSED_PARTS); return art ? art.getAttribute('src') || '' : ''; };
  const keyRows = () => {
    const rows = new Set(document.querySelectorAll('.card-row:not(.expanded):hover'));
    const focused = document.activeElement instanceof Element && document.activeElement.closest('.card-row:not(.expanded)');
    if (focused) rows.add(focused);
    return [...rows].filter((row) => row.getClientRects().length > 0);
  };
  // Every printing an open Printings sheet shows, each turned in its cover flow, so its copy is
  // laid in the card's own layout box rather than its turned outline.
  const PRINTING_PARTS = ':scope > img';
  const openPrintings = () => [...document.querySelectorAll('.bottom-sheet.show .cover-flow-stage > .cover-flow-card')].filter((card) => card.getClientRects().length > 0);
  // A card's details as a pane of their own beside the card, as on a wide swipe screen; a
  // drawer's panel crossfades with its drawer instead.
  const PANE_PARTS = ':scope > .panel-head, :scope > .panel-body';
  const openPanes = () => [...document.querySelectorAll('.card-details-panel')].filter((panel) => !panel.closest('.bottom-sheet') && panel.getClientRects().length > 0);
  // Every card image in view (a swipe card, a featured card, a stock card's text), its face
  // marked on its image or its stock card; its copy is laid in the image's own box, which may
  // float or turn. The copy holds until the new face's image has loaded or its stock card shows,
  // so the card never dips to empty.
  const IMAGE_PARTS = ':scope > img:not(.card-proxy-sizer):not(.card-image-ghost), :scope > .card-proxy-slot';
  const inView = (el) => { const r = el.getBoundingClientRect(); return r.width > 0 && r.bottom > 0 && r.top < window.innerHeight && r.right > 0 && r.left < window.innerWidth; };
  const openImages = () => [...document.querySelectorAll('.flippable-card-wrapper > .flip-face')].filter((face) => !face.closest('[data-drawer-ghost]') && inView(face));
  const settled = (box) => !!box.querySelector(':scope > img.img-loaded:not([data-drawer-ghost]), :scope > .card-proxy-slot:not([data-drawer-ghost])');
  // A row's own color is often see-through, so its copies take the first solid one behind it.
  const solidBehind = (el) => {
    for (let at = el; at; at = at.parentElement) {
      const fill = getComputedStyle(at).backgroundColor;
      if (fill && fill !== 'transparent' && !/^rgba\(.*,\s*0\)$/.test(fill)) return fill;
    }
    return getComputedStyle(document.body).backgroundColor;
  };
  // A face's own parts in the card details: what a flip or meld turns. A flip copies these and
  // everything after them in the same parent, which moves when a part's height changes, and
  // leaves the rest of the drawer (its title bar and foot) as it is. Each copy lies in its own
  // parent over the part as it shows, scrolled or not; a part inside another rides in that
  // one's copy.
  const FACE_PARTS = '.card-details-cost, .card-details-keys, .card-details-meld, .card-details-oracle, .card-details-facts';
  const faceSpan = (sheet) => {
    const span = new Set();
    const firsts = [...sheet.querySelectorAll(FACE_PARTS)].filter((part) => !part.parentElement.closest(FACE_PARTS) && !part.closest('[data-drawer-ghost]'));
    for (const first of firsts) {
      for (let at = first; at; at = at.nextElementSibling) if (!at.hasAttribute('data-drawer-ghost')) span.add(at);
    }
    return [...span];
  };
  // One copy per parent: a box over the parent's span, gaps and all, holding each part's copy
  // where the part shows. The box wears the parent's classes, so the copies keep their look.
  const facePartsOf = (sheet) => {
    const byParent = new Map();
    for (const live of faceSpan(sheet)) {
      if (live.getClientRects().length === 0) continue;
      const parent = live.parentElement;
      if (!byParent.has(parent)) byParent.set(parent, []);
      byParent.get(parent).push(live);
    }
    return [...byParent].map(([parent, lives]) => {
      const pr = parent.getBoundingClientRect();
      const rects = lives.map((live) => live.getBoundingClientRect());
      const top = Math.min(...rects.map((r) => r.top)), bottom = Math.max(...rects.map((r) => r.bottom));
      const left = Math.min(...rects.map((r) => r.left)), right = Math.max(...rects.map((r) => r.right));
      const copy = document.createElement('div');
      copy.className = parent.className;
      Object.assign(copy.style, { padding: '0', border: '0' });
      lives.forEach((live, i) => {
        const part = live.cloneNode(true);
        const r = rects[i];
        Object.assign(part.style, { position: 'absolute', left: (r.left - left) + 'px', top: (r.top - top) + 'px', width: r.width + 'px', height: r.height + 'px', margin: '0', boxSizing: 'border-box' });
        copy.appendChild(part);
      });
      return {
        live: lives[0], parent, copy, fill: solidBehind(parent),
        at: { left: left - pr.left - parent.clientLeft + parent.scrollLeft, top: top - pr.top - parent.clientTop + parent.scrollTop, width: right - left, height: bottom - top },
      };
    });
  };
  let pending = null, observer = null, expire = null;
  const shotsOf = (box, parts, local) => [...box.querySelectorAll(parts)].map((live) => ({
    live, copy: live.cloneNode(true), rect: live.getBoundingClientRect(), scroll: live.scrollTop,
    at: local ? { left: live.offsetLeft, top: live.offsetTop, width: live.offsetWidth, height: live.offsetHeight } : null,
  }));
  // A face's parts: each copy lies in its part's parent and fades out while the parts as they
  // now stand fade in. Every style is read before the first copy lands.
  const playFace = (surface, timing) => {
    const holds = new Map();
    for (const shot of surface.shots) {
      if (!holds.has(shot.parent)) holds.set(shot.parent, getComputedStyle(shot.parent).position === 'static');
    }
    const fresh = surface.fadeIn();
    let left = surface.shots.length;
    const done = () => {
      left -= 1;
      if (left === 0) for (const [parent, hold] of holds) if (hold) parent.style.position = '';
    };
    for (const [parent, hold] of holds) if (hold) parent.style.position = 'relative';
    for (const shot of surface.shots) {
      const ghost = shot.copy;
      ghost.setAttribute('data-drawer-ghost', '');
      ghost.setAttribute('aria-hidden', 'true');
      Object.assign(ghost.style, {
        position: 'absolute', left: shot.at.left + 'px', top: shot.at.top + 'px',
        width: shot.at.width + 'px', height: shot.at.height + 'px', margin: '0', boxSizing: 'border-box',
        overflow: 'hidden', pointerEvents: 'none', zIndex: '3', backgroundColor: shot.fill,
      });
      (shot.parent.isConnected ? shot.parent : surface.box).appendChild(ghost);
      ghost.animate([{ opacity: 1 }, { opacity: 0 }], timing).finished.then(() => { ghost.remove(); done(); }, () => { ghost.remove(); done(); });
    }
    for (const part of fresh) part.animate([{ opacity: 0 }, { opacity: 1 }], timing);
  };
  const play = () => {
    const was = pending;
    pending = null;
    if (!was) return;
    const timing = { duration: MS, easing: 'ease' };
    for (const surface of was.surfaces) {
      if (!surface.changed()) continue;
      if (surface.fadeIn) { playFace(surface, timing); continue; }
      const box = surface.box.getBoundingClientRect();
      const fill = surface.fill();
      // A row or a pane lays its copies over itself, so it holds them while they fade.
      const hold = getComputedStyle(surface.box).position === 'static';
      if (hold) surface.box.style.position = 'relative';
      let left = surface.shots.length;
      const done = () => { left -= 1; if (left === 0 && hold) surface.box.style.position = ''; };
      for (const shot of surface.shots) {
        const ghost = shot.copy;
        ghost.setAttribute('data-drawer-ghost', '');
        ghost.setAttribute('aria-hidden', 'true');
        const at = shot.at || { left: shot.rect.left - box.left, top: shot.rect.top - box.top, width: shot.rect.width, height: shot.rect.height };
        Object.assign(ghost.style, {
          position: 'absolute', left: at.left + 'px', top: at.top + 'px',
          width: at.width + 'px', height: at.height + 'px', margin: '0', boxSizing: 'border-box',
          overflow: 'hidden', pointerEvents: 'none', zIndex: '3', backgroundColor: fill,
        });
        surface.box.appendChild(ghost);
        ghost.scrollTop = shot.scroll;
        const fade = () => ghost.animate([{ opacity: 1 }, { opacity: 0 }], timing).finished.then(() => { ghost.remove(); done(); }, () => { ghost.remove(); done(); });
        if (surface.ready) {
          // An image fades in on its own once it has loaded: its copy waits for that.
          const until = Date.now() + 3000;
          const wait = () => {
            if (!ghost.isConnected) { done(); return; }
            if (surface.ready() || Date.now() > until) fade(); else requestAnimationFrame(wait);
          };
          wait();
        } else {
          fade();
          shot.live.animate([{ opacity: 0 }, { opacity: 1 }], timing);
        }
      }
    }
  };
  // `kind` is 'face' for a flip or meld, which turns the shown card, and 'card' for what may
  // show another card.
  const capture = (kind) => {
    if (reduce()) return;
    const surfaces = [];
    const sheet = openDrawer();
    if (sheet && kind === 'face') {
      const surface = {
        box: sheet,
        title: titleOf(sheet),
        face: faceOf(sheet),
        shots: facePartsOf(sheet),
        fadeIn: () => faceSpan(sheet),
      };
      surface.changed = () => sheet.classList.contains('show') && (titleOf(surface.box) !== surface.title || faceOf(surface.box) !== surface.face);
      surfaces.push(surface);
    } else if (sheet) {
      const surface = {
        box: sheet,
        title: titleOf(sheet),
        face: faceOf(sheet),
        shots: shotsOf(sheet, DRAWER_PARTS),
        fill: () => getComputedStyle(sheet).backgroundColor,
      };
      surface.changed = () => sheet.classList.contains('show') && (titleOf(surface.box) !== surface.title || faceOf(surface.box) !== surface.face);
      surfaces.push(surface);
    }
    for (const row of openRows()) {
      const surface = {
        box: row,
        face: faceOf(row),
        shots: shotsOf(row, kind === 'face' ? ROW_FACE_PARTS : ROW_PARTS).filter((shot) => shot.rect.width > 0 && shot.rect.height > 0),
        fill: () => solidBehind(row),
      };
      surface.changed = () => row.isConnected && row.classList.contains('expanded') && faceOf(row) !== surface.face;
      surfaces.push(surface);
    }
    for (const row of keyRows()) {
      const surface = {
        box: row,
        art: artOf(row),
        shots: shotsOf(row, COLLAPSED_PARTS).filter((shot) => shot.rect.width > 0 && shot.rect.height > 0),
        fill: () => solidBehind(row),
      };
      surface.changed = () => row.isConnected && !row.classList.contains('expanded') && artOf(row) !== surface.art;
      surfaces.push(surface);
    }
    for (const panel of openPanes()) {
      const surface = {
        box: panel,
        face: faceOf(panel),
        shots: shotsOf(panel, PANE_PARTS).filter((shot) => shot.rect.width > 0 && shot.rect.height > 0),
        fill: () => solidBehind(panel),
      };
      surface.changed = () => panel.isConnected && faceOf(panel) !== surface.face;
      surfaces.push(surface);
    }
    for (const card of openPrintings()) {
      const surface = {
        box: card,
        face: faceOf(card),
        shots: shotsOf(card, PRINTING_PARTS, true).filter((shot) => shot.at.width > 0 && shot.at.height > 0),
        fill: () => 'transparent',
      };
      surface.changed = () => card.isConnected && faceOf(card) !== surface.face;
      surfaces.push(surface);
    }
    for (const box of openImages()) {
      const surface = {
        box,
        face: faceOf(box),
        shots: shotsOf(box, IMAGE_PARTS, true).filter((shot) => shot.at.width > 0 && shot.at.height > 0),
        fill: () => 'transparent',
      };
      surface.changed = () => box.isConnected && faceOf(box) !== surface.face;
      surface.ready = () => settled(box);
      surfaces.push(surface);
    }
    if (!surfaces.length) return;
    pending = { surfaces };
    if (observer) observer.disconnect();
    clearTimeout(expire);
    // The callback runs in the task that changed the details, before it paints.
    observer = new MutationObserver(() => {
      observer.disconnect();
      observer = null;
      clearTimeout(expire);
      play();
    });
    for (const surface of surfaces) observer.observe(surface.box, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ['data-face', 'src'] });
    expire = setTimeout(() => { if (observer) observer.disconnect(); observer = null; pending = null; }, 600);
  };
  document.addEventListener('click', (e) => {
    const t = e.target instanceof Element ? e.target : null;
    if (!t) return;
    if (t.closest('[data-action=flip], [data-action=meld]')) capture('face');
    else if (t.closest('[data-swap=card]')) capture('card');
  }, true);
  // A held key swaps the card at once: its repeats capture nothing and drop what still fades.
  const drop = () => {
    if (observer) observer.disconnect();
    observer = null;
    pending = null;
    clearTimeout(expire);
    for (const ghost of document.querySelectorAll('[data-drawer-ghost]')) ghost.remove();
    const sheet = openDrawer();
    if (sheet) for (const part of sheet.querySelectorAll(DRAWER_PARTS + ', ' + FACE_PARTS)) for (const run of part.getAnimations()) run.cancel();
    for (const row of openRows()) {
      row.style.position = '';
      for (const part of row.querySelectorAll(ROW_PARTS)) for (const run of part.getAnimations()) run.cancel();
    }
    for (const row of keyRows()) {
      row.style.position = '';
      for (const part of row.querySelectorAll(COLLAPSED_PARTS)) for (const run of part.getAnimations()) run.cancel();
    }
    for (const panel of openPanes()) {
      panel.style.position = '';
      for (const part of panel.querySelectorAll(PANE_PARTS)) for (const run of part.getAnimations()) run.cancel();
    }
    for (const card of openPrintings()) for (const part of card.querySelectorAll(PRINTING_PARTS)) for (const run of part.getAnimations()) run.cancel();
  };
  document.addEventListener('keydown', (e) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (e.repeat) { drop(); return; }
    capture(e.key === 'v' || e.key === 'V' ? 'face' : 'card');
  }, true);
})();
";

/// Installs the crossfade on the page, once.
pub(crate) fn use_drawer_swap() {
    use_hook(install);
}

/// Installs the crossfade on the page; a page that has it already keeps it.
pub(crate) fn install() {
    document::eval(&SWAP_JS.replace("__MS__", &SWAP_MS.to_string()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_key_swaps_at_once_and_clears_the_ghosts() {
        assert!(
            SWAP_JS.contains("if (e.repeat) { drop(); return; }"),
            "a key repeat captures nothing and drops what still fades"
        );
        assert!(
            SWAP_JS.contains("const drop = () => {"),
            "the drop clears the pending capture and every ghost"
        );
        assert!(
            SWAP_JS.contains("for (const ghost of document.querySelectorAll('[data-drawer-ghost]')) ghost.remove();"),
            "{SWAP_JS}"
        );
    }

    #[test]
    fn a_face_change_plays_as_a_card_swap_does() {
        assert!(
            SWAP_JS.contains("const faceOf = (el) =>"),
            "a surface's face is read from its face markers: {SWAP_JS}"
        );
        assert!(
            SWAP_JS.contains(
                "titleOf(surface.box) !== surface.title || faceOf(surface.box) !== surface.face"
            ),
            "the drawer plays on a new card or a new face: {SWAP_JS}"
        );
    }

    #[test]
    fn an_open_card_row_crossfades_its_art_and_detail() {
        assert!(
            SWAP_JS.contains("document.querySelectorAll('.card-row.expanded')"),
            "{SWAP_JS}"
        );
        assert!(
            SWAP_JS.contains(":scope > .card-row-compact > .card-row-art, :scope > .card-row-collapse > .card-row-collapse-inner"),
            "{SWAP_JS}"
        );
    }

    #[test]
    fn an_open_card_row_turn_crossfades_only_its_detail() {
        assert!(
            SWAP_JS.contains(
                "const ROW_FACE_PARTS = ':scope > .card-row-collapse > .card-row-collapse-inner';"
            ),
            "{SWAP_JS}"
        );
        assert!(
            SWAP_JS.contains("shotsOf(row, kind === 'face' ? ROW_FACE_PARTS : ROW_PARTS)"),
            "a flip or meld leaves the row's turning art uncopied: {SWAP_JS}"
        );
    }

    #[test]
    fn a_flip_or_meld_tap_captures_as_a_key_does() {
        for action in crate::data_action::FLIP_OR_MELD {
            assert!(
                SWAP_JS.contains(&format!("[data-action={action}]")),
                "{action}: {SWAP_JS}"
            );
        }
    }

    #[test]
    fn a_flip_or_meld_copies_only_the_drawer_s_face() {
        assert!(
            SWAP_JS.contains("const FACE_PARTS = '.card-details-cost, .card-details-keys, .card-details-meld, .card-details-oracle, .card-details-facts';"),
            "a face's own parts: its cost, kind, meld line, oracle text and stats"
        );
        assert!(
            SWAP_JS.contains(
                "if (t.closest('[data-action=flip], [data-action=meld]')) capture('face');"
            ) && SWAP_JS.contains("else if (t.closest('[data-swap=card]')) capture('card');"),
            "a flip or meld turns the face; a card opener (`data-swap=\"card\"`) shows another card"
        );
        assert!(
            SWAP_JS.contains("if (sheet && kind === 'face')")
                && SWAP_JS.contains("shots: facePartsOf(sheet)"),
            "the drawer copies its face's parts on a flip, its whole title bar and content otherwise"
        );
    }

    #[test]
    fn a_face_copy_lies_in_its_part_s_parent_where_the_part_shows() {
        assert!(
            SWAP_JS.contains("!part.parentElement.closest(FACE_PARTS)"),
            "a part inside another part rides in its copy"
        );
        assert!(
            SWAP_JS.contains("for (let at = first; at; at = at.nextElementSibling)"),
            "what follows a part in its parent moves with its height, so it crossfades too"
        );
        assert!(
            SWAP_JS.contains("top: top - pr.top - parent.clientTop + parent.scrollTop"),
            "a copy in a scrolled parent lies over its parts"
        );
        assert!(
            SWAP_JS.contains("copy.className = parent.className;"),
            "the copy's box wears its parent's classes, so the parts' copies keep their look"
        );
    }

    #[test]
    fn a_face_swap_reads_every_style_before_it_lays_a_copy() {
        let body = SWAP_JS
            .split_once("const playFace = (surface, timing) => {")
            .map_or("", |(_, rest)| rest);
        let read = body.find("getComputedStyle(shot.parent)");
        let write = body.find("appendChild(ghost)");
        assert!(
            read.is_some() && write.is_some() && read < write,
            "a style read after a copy lands restyles the page once per copy: {body}"
        );
    }

    #[test]
    fn every_visible_printing_crossfades_together() {
        assert!(
            SWAP_JS.contains("const openPrintings = () =>"),
            "the open Printings sheet's printings are surfaces: {SWAP_JS}"
        );
        assert!(
            SWAP_JS.contains(".cover-flow-stage > .cover-flow-card"),
            "each printing in the cover flow: {SWAP_JS}"
        );
        assert!(
            SWAP_JS.contains("offsetLeft"),
            "a turned card's copy is laid in its own layout box, not its turned outline: {SWAP_JS}"
        );
    }

    #[test]
    fn a_details_pane_beside_the_card_crossfades_its_head_and_body() {
        assert!(
            SWAP_JS.contains("const openPanes = () =>"),
            "a details panel outside any drawer is a surface: {SWAP_JS}"
        );
        assert!(
            SWAP_JS.contains("!panel.closest('.bottom-sheet')"),
            "a drawer's own panel crossfades with its drawer, once: {SWAP_JS}"
        );
        assert!(
            SWAP_JS.contains(":scope > .panel-head, :scope > .panel-body"),
            "{SWAP_JS}"
        );
    }

    #[test]
    fn a_row_s_keyboard_ring_is_the_row_s_own_edge_clear_of_its_ghost_copies() {
        let (_, rule) = crate::MAGIC_CSS
            .split_once(".card-row:has(> .card-row-compact:focus-visible) {")
            .unwrap_or_else(|| panic!("the row's ring is drawn on the row"));
        let (rule, _) = rule.split_once('}').unwrap();
        assert!(
            rule.contains("box-shadow: inset 0 0 0 2px var(--accent-primary)"),
            "the ring is the row's inset edge, in its padding, where no copy lies: {rule}"
        );
    }

    #[test]
    fn a_collapsed_row_crossfades_its_thumbnail() {
        assert!(
            SWAP_JS.contains("const keyRows = () =>"),
            "the collapsed row under the pointer or the keyboard is a surface: {SWAP_JS}"
        );
        assert!(
            SWAP_JS.contains("document.activeElement"),
            "the keyboard cursor's row is the focused one: {SWAP_JS}"
        );
        assert!(
            SWAP_JS.contains("const artOf = (row) =>"),
            "a collapsed row changes when its thumbnail does: {SWAP_JS}"
        );
    }

    #[test]
    fn a_card_image_crossfades_and_holds_the_old_face_until_the_new_one_is_in() {
        assert!(SWAP_JS.contains("const openImages = () =>"), "{SWAP_JS}");
        assert!(
            SWAP_JS.contains(".flippable-card-wrapper > .flip-face"),
            "every card image, the swipe card, a featured card, a stock card: {SWAP_JS}"
        );
        assert!(
            SWAP_JS.contains("surface.ready"),
            "the old face holds until the new face's image or text is in, so it never dips: {SWAP_JS}"
        );
    }

    #[test]
    fn the_script_carries_its_duration() {
        let script = SWAP_JS.replace("__MS__", &SWAP_MS.to_string());
        assert!(script.contains("const MS = 200;"));
        assert!(!script.contains("__MS__"));
    }
}
