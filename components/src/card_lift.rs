//! Card lift: a card taken up off the screen to look at. It grows out of the Image button that
//! opened it, or off its swipe stack for a double tap on the top card, to the middle of the window,
//! large, over a dimmed screen. A drag on it tilts it in 3D, and letting go eases
//! it back to face the viewer; a double-faced card dragged far enough turns over and rests on its
//! other face. A clear tap on the dimmed screen sets it back down into where it came from.
//!
//! Rust only mounts it and says when it closes. The motion runs in [`LIFT_JS`], installed once
//! per page: a pointer move notes where the pointer is, and one animation frame writes the tilt
//! into the card's CSS variables. Reduced motion lifts and sets it down at once and rests a tilt
//! at once; a drag still tilts it.

use std::cell::RefCell;
use std::rc::Rc;

use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::{ImageSize, ScryfallData};
use zwipe_ui::card::finish::Finish;

use crate::icons::{DockIcon, FLIP};
use crate::{FlippableCardImage, data_action, use_shown_finish};

/// How long the lift and the set-down run, in milliseconds. A host waits this long after a close
/// before it clears the card, so the set-down plays out.
pub const CARD_LIFT_MS: u64 = 400;

/// How far a press may move, in CSS pixels, and still count as a tap that sets the card down.
const TAP_SLOP: f64 = 10.0;

/// The lift's motion, installed once per page as `window.__zwipeLift`.
///
/// It notes the Image button or top swipe card last pressed, in the capture phase ahead of every
/// handler, and that element is the lift's source: the card grows out of its box (a swipe card's
/// art, not the card's larger box), scaled to the box's area, and `close` shrinks it back in. A
/// swipe card lifted with nothing pressed (by a key) comes off the top of its stack. A swipe card
/// comes forward off the stack and sets back onto it, hidden while its card is up; a button stays
/// as it is the whole time. `drop` shows a hidden swipe card again at once. A tap on the dim that
/// sets the card down swallows the press and the click a touch screen sends after it, so nothing
/// under the dim takes the tap. A press on the card captures the pointer: each move notes the tilt
/// the pointer asks for, and the next animation frame draws it, so a frame draws once however many
/// moves came in. Letting go rests the tilt on a gentle spring: face on for a single-faced card,
/// which can tilt only so far that its back never shows, and on the nearer face for a double-faced
/// one. The lift and the set-down both ease out: the card moves at once and settles. It stays solid
/// through a set-down and fades only in its last stretch, as it reaches its box. A face whose
/// image is still loading as the card lifts grows as a pulsing ghost of the card, and the image
/// eases in over it once loaded and decoded; one that never loads keeps the ghost.
const LIFT_JS: &str = r"if (!window.__zwipeLift) {
  const L = window.__zwipeLift = { anchor: null, at: 0, src: null, end: null, watcher: null, rx: 0, ry: 0, tx: 0, ty: 0, vx: 0, vy: 0 };
  const MS = 400, TAP = 10, SWALLOW_MS = 700, EASE = 'cubic-bezier(0.22, 0.61, 0.36, 1)', FADE_MS = 400;
  // How far into a grow the card is fully shown, and into a set-down it starts to fade.
  const SHOW = 0.15, HIDE = 0.8;
  const PER_PX = 0.4, MAX_X = 22, MAX_Y = 32, STIFF = 120, DAMP = 14;
  const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
  const onScreen = (el) => { if (!el || !el.isConnected) return false; const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0 && r.bottom > 0 && r.top < innerHeight && r.right > 0 && r.left < innerWidth; };
  const card = () => document.querySelector('.card-lift .card-lift-card');
  const place = () => document.querySelector('.card-lift .card-lift-place');
  const mark = (e) => { const b = e.target instanceof Element ? e.target.closest('[data-action=image], .swipe-stack-card.top') : null; if (b) { L.anchor = b; L.at = performance.now(); } };
  document.addEventListener('pointerdown', mark, true);
  document.addEventListener('click', mark, true);
  // A key lifts with nothing pressed; a key that presses a button notes it again in its click.
  document.addEventListener('keydown', () => { L.anchor = null; }, true);
  // The box a lift grows out of and sets back into: a swipe card's art, inside the card's larger
  // box, else the source itself.
  const boxOf = (el) => {
    const art = el.matches('.swipe-stack-card') ? [...el.querySelectorAll('.flip-face img, .card-proxy-slot, img')].find(onScreen) : null;
    return (art || el).getBoundingClientRect();
  };
  // A tap on the dim, outside the card and its buttons: it sets the card down, and the click a
  // touch screen sends after it, aimed at whatever is under the dim, is swallowed.
  const onDim = (e) => e.target instanceof Element && e.target.closest('.card-lift') && !e.target.closest('.card-lift-card, button');
  let dimAt = null;
  L.swallow = 0;
  document.addEventListener('pointerdown', (e) => {
    L.swallow = 0;
    dimAt = onDim(e) ? [e.clientX, e.clientY] : null;
    if (dimAt) e.preventDefault();
  }, true);
  document.addEventListener('pointerup', (e) => {
    if (dimAt && onDim(e) && Math.hypot(e.clientX - dimAt[0], e.clientY - dimAt[1]) <= TAP) { e.preventDefault(); L.swallow = performance.now() + SWALLOW_MS; }
    dimAt = null;
  }, true);
  for (const type of ['mousedown', 'mouseup', 'click']) {
    window.addEventListener(type, (e) => {
      if (performance.now() < L.swallow && !(e.target instanceof Element && e.target.closest('.card-lift-card, .card-lift button'))) { e.preventDefault(); e.stopPropagation(); }
      if (type === 'click') L.swallow = 0;
    }, true);
  }
  // The tilt as the card's variables: its two angles, and the sheen's offset, which follows the
  // tilt of the face toward the viewer.
  const draw = () => {
    const c = card();
    if (!c) return;
    const facing = ((L.ry % 180) + 270) % 180 - 90;
    c.style.setProperty('--lift-rx', L.rx.toFixed(2) + 'deg');
    c.style.setProperty('--lift-ry', L.ry.toFixed(2) + 'deg');
    c.style.setProperty('--lift-sx', (facing - L.rx).toFixed(2));
  };
  let drag = null, raf = 0, last = 0;
  const tick = (t) => {
    raf = 0;
    if (drag) { L.rx = drag.rx; L.ry = drag.ry; draw(); return; }
    const dt = last ? Math.min(0.032, (t - last) / 1000) : 1 / 60;
    last = t;
    L.vx += (-STIFF * (L.rx - L.tx) - DAMP * L.vx) * dt;
    L.vy += (-STIFF * (L.ry - L.ty) - DAMP * L.vy) * dt;
    L.rx += L.vx * dt; L.ry += L.vy * dt;
    if (Math.abs(L.rx - L.tx) + Math.abs(L.ry - L.ty) < 0.05 && Math.abs(L.vx) + Math.abs(L.vy) < 0.05) {
      L.rx = L.tx; L.ry = L.ty; L.vx = 0; L.vy = 0; last = 0; draw(); return;
    }
    draw();
    raf = requestAnimationFrame(tick);
  };
  const kick = () => { if (!raf) raf = requestAnimationFrame(tick); };
  const rest = () => {
    if (still()) { L.rx = L.tx; L.ry = L.ty; L.vx = 0; L.vy = 0; draw(); return; }
    last = 0; kick();
  };
  document.addEventListener('pointerdown', (e) => {
    const c = card();
    if (!c || e.button !== 0 || !(e.target instanceof Element) || !c.contains(e.target) || e.target.closest('button')) return;
    if (c.closest('.card-lift').classList.contains('dismissing')) return;
    e.preventDefault();
    c.setPointerCapture(e.pointerId);
    drag = { id: e.pointerId, x: e.clientX, y: e.clientY, rx0: L.rx, ry0: L.ry, rx: L.rx, ry: L.ry, two: c.classList.contains('card-lift-two') };
    L.vx = 0; L.vy = 0;
  });
  document.addEventListener('pointermove', (e) => {
    if (!drag || e.pointerId !== drag.id) return;
    drag.rx = Math.max(-MAX_X, Math.min(MAX_X, drag.rx0 - (e.clientY - drag.y) * PER_PX));
    const ry = drag.ry0 + (e.clientX - drag.x) * PER_PX;
    drag.ry = drag.two ? ry : Math.max(-MAX_Y, Math.min(MAX_Y, ry));
    kick();
  });
  const release = (e) => {
    if (!drag || e.pointerId !== drag.id) return;
    L.rx = drag.rx; L.ry = drag.ry;
    const two = drag.two;
    drag = null;
    L.tx = 0; L.ty = two ? Math.round(L.ry / 180) * 180 : 0;
    rest();
  };
  document.addEventListener('pointerup', release);
  document.addEventListener('pointercancel', release);
  L.flip = () => { L.tx = 0; L.ty = (Math.round(L.ry / 180) + 1) * 180; rest(); };
  // Grows the card out of `from` (`open`) or shrinks it back in (`close`). With no `from` it
  // rises into place, or sinks away. `start`, when given, is where a set-down begins: the frame a
  // grow still running had reached, so a close mid-grow turns back from there instead of jumping
  // to full size first. The transform eases out; the opacity runs on its own clock, so the card
  // shows in the first 15% of a grow and stays solid until the last 20% of a set-down, when it
  // is nearly in its box.
  const morph = (p, from, way, start) => {
    const opening = way === 'open', to = p.getBoundingClientRect();
    let small;
    if (from) {
      const s = Math.sqrt((from.width * from.height) / (to.width * to.height));
      const x = from.left + from.width / 2 - (to.left + to.width / 2), y = from.top + from.height / 2 - (to.top + to.height / 2);
      small = 'translate(' + x + 'px, ' + y + 'px) scale(' + s + ')';
    } else {
      small = 'translateY(24px) scale(0.96)';
    }
    const fades = !(from && L.src && L.src.matches('.swipe-stack-card'));
    const shown = start ? Number(start.opacity) : 1;
    const timing = { duration: MS, fill: 'forwards' };
    const moves = [p.animate(opening ? [{ transform: small }, { transform: 'none' }] : [{ transform: start ? start.transform : 'none' }, { transform: small }], { ...timing, easing: EASE })];
    if (fades) moves.push(p.animate(opening ? [{ opacity: 0 }, { opacity: 1, offset: SHOW }, { opacity: 1 }] : [{ opacity: shown }, { opacity: shown, offset: HIDE }, { opacity: 0 }], timing));
    let done = false;
    const end = () => {
      if (done) return; done = true;
      if (opening) for (const a of moves) a.cancel(); else L.drop();
      if (L.end === end) L.end = null;
    };
    L.end = end;
    Promise.all(moves.map((a) => a.finished)).then(end, () => {});
  };
  // A face whose image has not loaded shows a ghost of the card that pulses until it has; the
  // image then eases in over the ghost, which goes once it is covered. A failed image keeps it.
  const watch = (c) => {
    for (const img of c.querySelectorAll('.card-lift-face > img')) {
      if (img.complete && img.naturalWidth > 0) continue;
      const face = img.parentElement;
      face.dataset.liftLoading = '1';
      img.addEventListener('load', () => {
        img.decode().catch(() => {}).then(() => {
          if (!img.naturalWidth || !face.isConnected) return;
          face.dataset.liftLoading = 'in';
          setTimeout(() => { if (face.dataset.liftLoading === 'in') delete face.dataset.liftLoading; }, still() ? 0 : FADE_MS);
        });
      }, { once: true });
    }
  };
  L.open = () => {
    const p = place(), c = card();
    if (!p || !c) return;
    if (L.end) L.end();
    L.drop();
    drag = null;
    L.rx = 0; L.ry = c.classList.contains('card-lift-two') && c.dataset.liftFace === '1' ? 180 : 0;
    L.tx = L.rx; L.ty = L.ry; L.vx = 0; L.vy = 0;
    draw();
    watch(c);
    const pressed = L.anchor && performance.now() - L.at < 2000 && onScreen(L.anchor) ? L.anchor : null;
    L.src = pressed || (p.closest('.card-lift-full') ? document.querySelector('.swipe-stack-card.top') : null);
    // The set-down starts as the host's `dismissing` class lands, in the task that applies it, so
    // the card leaves in the frame the dim starts to fade instead of waiting a frame or more for
    // the host's close script.
    const lift = p.closest('.card-lift');
    if (L.watcher) L.watcher.disconnect();
    L.watcher = new MutationObserver(() => { if (lift.classList.contains('dismissing')) L.close(); });
    L.watcher.observe(lift, { attributes: true, attributeFilter: ['class'] });
    if (still()) return;
    if (L.src && L.src.matches('.swipe-stack-card')) L.src.classList.add('card-lift-source');
    morph(p, L.src ? boxOf(L.src) : null, 'open');
  };
  L.close = () => {
    const p = place();
    if (!p || p.dataset.closing) return;
    p.dataset.closing = '1';
    if (L.watcher) { L.watcher.disconnect(); L.watcher = null; }
    const growing = p.getAnimations().length > 0, now = getComputedStyle(p);
    const start = growing ? { transform: now.transform, opacity: now.opacity } : null;
    if (L.end) L.end();
    drag = null;
    const shown = L.src && onScreen(L.src);
    if (still()) { L.drop(); return; }
    L.tx = 0; L.ty = Math.round(L.ry / 180) * 180; rest();
    morph(p, shown ? boxOf(L.src) : null, 'close', start);
  };
  L.drop = () => { if (L.src) L.src.classList.remove('card-lift-source'); L.src = null; };
}";

/// Lifts the card that just mounted. See [`LIFT_JS`].
const OPEN_JS: &str = "window.__zwipeLift && window.__zwipeLift.open();";

/// Sets the lifted card down. See [`LIFT_JS`].
const CLOSE_JS: &str = "window.__zwipeLift && window.__zwipeLift.close();";

/// Shows the card image the lift came out of again, at once, as the lift unmounts.
const DROP_JS: &str = "window.__zwipeLift && window.__zwipeLift.drop();";

/// Turns a double-faced card over to its other face.
const FLIP_JS: &str = "window.__zwipeLift && window.__zwipeLift.flip();";

/// Installs the lift's motion (`LIFT_JS`) on the page. A host that can open a [`CardLift`]
/// calls it where it is always mounted, so the Image button pressed first is already noted and the
/// first lift grows out of its card.
pub fn use_card_lift() {
    use_hook(|| {
        document::eval(LIFT_JS);
    });
}

/// The card `sd` lifted over a dimmed screen, opened on face `face` (0 = front): a printed card,
/// matte with an edge shadow, with a light sheen only when `finish` shines: the copy's own finish
/// where the host has one, else the printing's ([`Finish::of`]). A drag tilts it, a double-faced card turns over when dragged far enough or by its Flip
/// button, and a clear tap on the dimmed screen calls `on_close`. The host keeps it mounted with
/// `closing` set for [`CARD_LIFT_MS`] after that, while it sets down. `style` goes on both
/// layers, for the host's overlay stacking. The layers keep the last `style` the host gave while
/// open for as long as the lift stays mounted, since a host's overlay place goes as the card sets
/// down (on Back, a render before `closing` arrives) and the card would otherwise set down under
/// the sheet it was lifted from. `full` draws it to fill most of the screen, as a
/// swipe card comes forward off its stack. The layer keeps the `image-preview-container` class,
/// which the keyboard guards and the flip key look for.
#[component]
pub fn CardLift(
    sd: ScryfallData,
    #[props(default)] face: usize,
    closing: bool,
    #[props(default)] style: Option<String>,
    #[props(default)] full: bool,
    #[props(default)] finish: Option<Finish>,
    on_close: EventHandler<()>,
) -> Element {
    use_card_lift();
    use_drop(|| {
        document::eval(DROP_JS);
    });
    use_effect(use_reactive!(|closing| {
        if closing {
            document::eval(CLOSE_JS);
        }
    }));
    let mut pressed: Signal<Option<(f64, f64)>> = use_signal(|| None);
    let placed_style: Rc<RefCell<Option<String>>> = use_hook(|| Rc::new(RefCell::new(None)));
    let style = match style {
        Some(style) if !closing => {
            placed_style.replace(Some(style.clone()));
            Some(style)
        }
        style => placed_style.borrow().clone().or(style),
    };

    let finish = use_shown_finish(&sd, finish);
    let shines = finish != Finish::Matte;
    let two = sd.face_count() > 1;
    let name_of = |index: usize| {
        sd.card_faces
            .as_ref()
            .and_then(|faces| faces.get(index))
            .map_or_else(|| sd.name.clone(), |face| face.name.clone())
    };
    let front = sd
        .face_image_url(0, ImageSize::Large)
        .map(|url| (url.to_owned(), name_of(0)));
    let back = if two {
        sd.face_image_url(1, ImageSize::Large)
            .map(|url| (url.to_owned(), name_of(1)))
    } else {
        None
    };
    let shown_face = if two { face.min(1) } else { 0 };
    let card_class = if two {
        "card-lift-card card-lift-two"
    } else {
        "card-lift-card"
    };

    rsx! {
        div {
            class: if closing { "sheet-backdrop show card-lift-backdrop closing" } else { "sheet-backdrop show card-lift-backdrop" },
            style: style.clone(),
        }
        div {
            class: format!(
                "image-preview-container show card-lift{}{}",
                if closing { " dismissing" } else { "" },
                if full { " card-lift-full" } else { "" },
            ),
            style,
            onpointerdown: move |e| {
                let at = e.client_coordinates();
                pressed.set(Some((at.x, at.y)));
            },
            // A press and a release, not a click, so a tap right after another still counts on a
            // touch screen, where the browser can fold two quick taps into one click.
            onpointerup: move |e| {
                let at = e.client_coordinates();
                let tap = pressed().is_some_and(|(x, y)| (at.x - x).hypot(at.y - y) <= TAP_SLOP);
                pressed.set(None);
                if tap && !closing {
                    on_close.call(());
                }
            },
            div {
                class: "card-lift-place",
                onmounted: move |_| {
                    document::eval(OPEN_JS);
                },
                div {
                    class: card_class,
                    "data-finish": finish.name(),
                    "data-lift-face": "{shown_face}",
                    onpointerdown: move |e| e.stop_propagation(),
                    onpointerup: move |e| e.stop_propagation(),
                    div { class: "card-lift-face card-lift-front",
                        match front {
                            Some((url, alt)) => rsx! {
                                img { src: "{url}", alt: "{alt}", draggable: false }
                            },
                            None => rsx! {
                                FlippableCardImage {
                                    sd: sd.clone(),
                                    size: ImageSize::Large,
                                    class: "card-lift-proxy".to_string(),
                                    flippable: false,
                                    draggable: false,
                                }
                            },
                        }
                        if shines {
                            div { class: "card-lift-shine" }
                        }
                    }
                    if let Some((url, alt)) = back {
                        div { class: "card-lift-face card-lift-back",
                            img { src: "{url}", alt: "{alt}", draggable: false }
                            if shines {
                                div { class: "card-lift-shine" }
                            }
                        }
                    }
                }
                if two {
                    button {
                        r#type: "button",
                        class: "card-flip-button card-lift-flip",
                        "aria-label": "Flip",
                        title: "Flip",
                        "data-action": data_action::FLIP,
                        onpointerdown: move |e| e.stop_propagation(),
                        onpointerup: move |e| e.stop_propagation(),
                        onclick: move |e| {
                            e.stop_propagation();
                            document::eval(FLIP_JS);
                        },
                        DockIcon { path: FLIP }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_and_the_host_wait_the_same_time() {
        assert!(LIFT_JS.contains(&format!("const MS = {CARD_LIFT_MS},")));
    }

    #[test]
    fn the_backdrop_fades_for_as_long_as_the_card_sets_down() {
        let css = include_str!("../assets/screens/screens-b.css");
        let rule = format!("transition: opacity {CARD_LIFT_MS}ms ease-out;");
        assert!(css.contains(&rule), "{rule}");
    }

    /// The class the layer takes as it sets down is the one the script watches to start the
    /// set-down, so the card leaves in the frame the class lands.
    #[test]
    fn the_script_sets_the_card_down_as_the_layer_turns_dismissing() {
        assert!(LIFT_JS.contains("lift.classList.contains('dismissing')) L.close();"));
    }

    /// A host whose overlay place goes when `placed` clears, as a host's back-stack place goes
    /// when its overlay closes: on a tap, in the same render that starts the set-down; on Back,
    /// one render before it.
    #[derive(Clone, Copy)]
    struct Host {
        closing: Signal<bool>,
        placed: Signal<bool>,
    }

    thread_local! {
        static HOST: std::cell::Cell<Option<Host>> = const { std::cell::Cell::new(None) };
    }

    fn host() -> Element {
        let closing = use_signal(|| false);
        let placed = use_signal(|| true);
        HOST.with(|h| h.set(Some(Host { closing, placed })));
        let card: zwipe_core::domain::card::Card =
            serde_json::from_str(include_str!("../../zwipe-ui/src/test_support/card.json"))
                .expect("the fixture parses");
        let style = (placed() && !closing()).then(|| "--overlay-z: 1005;".to_owned());
        rsx! {
            CardLift { sd: card.scryfall_data, closing: closing(), style, on_close: |()| {} }
        }
    }

    #[test]
    fn the_card_sets_down_at_the_overlay_place_it_had_open() {
        let mut dom = VirtualDom::new(host);
        dom.rebuild_in_place();
        let open = dioxus_ssr::render(&dom);
        assert_eq!(open.matches("--overlay-z: 1005;").count(), 2, "{open}");

        let mut closing = HOST
            .with(std::cell::Cell::get)
            .expect("the host rendered")
            .closing;
        dom.in_runtime(|| closing.set(true));
        dom.render_immediate_to_vec();
        let setting_down = dioxus_ssr::render(&dom);
        assert!(setting_down.contains("dismissing"), "{setting_down}");
        assert_eq!(
            setting_down.matches("--overlay-z: 1005;").count(),
            2,
            "both layers stay over the sheet: {setting_down}"
        );
    }

    #[test]
    fn the_card_sets_down_over_the_sheet_when_back_closes_it() {
        let mut dom = VirtualDom::new(host);
        dom.rebuild_in_place();
        let Host {
            mut closing,
            mut placed,
        } = HOST.with(std::cell::Cell::get).expect("the host rendered");

        dom.in_runtime(|| placed.set(false));
        dom.render_immediate_to_vec();
        dom.in_runtime(|| closing.set(true));
        dom.render_immediate_to_vec();
        let setting_down = dioxus_ssr::render(&dom);
        assert!(setting_down.contains("dismissing"), "{setting_down}");
        assert_eq!(
            setting_down.matches("--overlay-z: 1005;").count(),
            2,
            "both layers stay over the sheet: {setting_down}"
        );
    }

    #[test]
    fn the_ghost_stays_until_the_image_has_eased_in() {
        let css = include_str!("../assets/screens/screens-b.css");
        assert!(LIFT_JS.contains("FADE_MS = 400;"));
        assert!(css.contains("transition: opacity 0.4s ease-out;"));
    }
}
