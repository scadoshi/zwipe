//! Card lift: a card taken up off the screen to look at. It grows out of the card image nearest
//! the Image button that opened it (or out of the button, when no card image is near) to the middle
//! of the window, large, over a dimmed screen. A drag on it tilts it in 3D, and letting go eases
//! it back to face the viewer; a double-faced card dragged far enough turns over and rests on its
//! other face. A clear tap on the dimmed screen sets it back down into where it came from.
//!
//! Rust only mounts it and says when it closes. The motion runs in [`LIFT_JS`], installed once
//! per page: a pointer move notes where the pointer is, and one animation frame writes the tilt
//! into the card's CSS variables. Reduced motion lifts and sets it down at once and rests a tilt
//! at once; a drag still tilts it.

use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::{ImageSize, ScryfallData};
use zwipe_ui::card::finish::Finish;

use crate::icons::{DockIcon, FLIP};
use crate::{FlippableCardImage, data_action};

/// How long the lift and the set-down run, in milliseconds. A host waits this long after a close
/// before it clears the card, so the set-down plays out.
pub const CARD_LIFT_MS: u64 = 280;

/// How far a press may move, in CSS pixels, and still count as a tap that sets the card down.
const TAP_SLOP: f64 = 10.0;

/// The lift's motion, installed once per page as `window.__zwipeLift`.
///
/// It notes the Image button or top swipe card last pressed, in the capture phase ahead of every
/// handler. A swipe card is its own source: the lift comes forward off the stack and sets back
/// onto it. A button inside an element with `data-lift-source` (a swipe screen's dock) grows the
/// lift out of the element that selector names. `open`
/// finds the card image nearest that button (the first one on screen in the button's closest
/// ancestors, looking no further out than the card's own row, sheet, dialog, panel or screen,
/// else the button), hides it, and grows the lifted card out of its box, scaled to the box's
/// area so a landscape art crop and a whole card both read as the card's start. `close`
/// shrinks the card back into that box and shows it again at the end, and `drop` shows it again
/// at once. A press on the card captures the pointer: each move notes the tilt the pointer asks
/// for, and the next animation frame draws it, so a frame draws once however many moves came in.
/// Letting go rests the tilt on a gentle spring: face on for a single-faced card, which can tilt
/// only so far that its back never shows, and on the nearer face for a double-faced one.
const LIFT_JS: &str = r"if (!window.__zwipeLift) {
  const L = window.__zwipeLift = { anchor: null, at: 0, src: null, end: null, rx: 0, ry: 0, tx: 0, ty: 0, vx: 0, vy: 0 };
  const MS = 280, EASE = 'cubic-bezier(0.23, 1, 0.32, 1)', BACK_EASE = 'cubic-bezier(0.25, 0.46, 0.45, 0.94)';
  const PER_PX = 0.4, MAX_X = 22, MAX_Y = 32, STIFF = 120, DAMP = 14;
  const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
  const onScreen = (el) => { if (!el || !el.isConnected) return false; const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0 && r.bottom > 0 && r.top < innerHeight && r.right > 0 && r.left < innerWidth; };
  const card = () => document.querySelector('.card-lift .card-lift-card');
  const place = () => document.querySelector('.card-lift .card-lift-place');
  const mark = (e) => { const b = e.target instanceof Element ? e.target.closest('[data-action=image], .swipe-stack-card.top') : null; if (b) { L.anchor = b; L.at = performance.now(); } };
  document.addEventListener('pointerdown', mark, true);
  document.addEventListener('click', mark, true);
  L.sourceOf = (button) => {
    if (button.matches('.swipe-stack-card')) return button;
    const host = button.closest('[data-lift-source]');
    if (host) { const target = document.querySelector(host.dataset.liftSource); if (target && onScreen(target)) return target; }
    for (let el = button.parentElement; el && el !== document.body; el = el.parentElement) {
      const image = [...el.querySelectorAll('img[data-face], .card-proxy-slot, img.card-row-art')].find((i) => !i.closest('.card-lift') && onScreen(i));
      if (image) return image;
      if (el.matches('.card-row, .bottom-sheet, [role=dialog], .panel-card, .screen')) break;
    }
    return button;
  };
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
  // rises into place, or sinks away.
  const morph = (p, from, way) => {
    const opening = way === 'open', to = p.getBoundingClientRect();
    let small;
    if (from) {
      const s = Math.sqrt((from.width * from.height) / (to.width * to.height));
      const x = from.left + from.width / 2 - (to.left + to.width / 2), y = from.top + from.height / 2 - (to.top + to.height / 2);
      small = { transform: 'translate(' + x + 'px, ' + y + 'px) scale(' + s + ')', opacity: L.src && L.src.matches('img, .card-proxy-slot, .swipe-stack-card') ? 1 : 0 };
    } else {
      small = { transform: 'translateY(24px) scale(0.96)', opacity: 0 };
    }
    const full = { transform: 'none', opacity: 1 };
    const a = p.animate(opening ? [small, full] : [full, small], { duration: MS, easing: opening ? EASE : BACK_EASE, fill: 'forwards' });
    let done = false;
    const end = () => {
      if (done) return; done = true;
      if (opening) a.cancel(); else L.drop();
      if (L.end === end) L.end = null;
    };
    L.end = end;
    a.finished.then(end, () => {});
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
    const pressed = L.anchor && performance.now() - L.at < 2000 && onScreen(L.anchor) ? L.anchor : null;
    L.src = pressed ? L.sourceOf(pressed) : null;
    if (still()) return;
    if (L.src) L.src.classList.add('card-lift-source');
    morph(p, L.src ? L.src.getBoundingClientRect() : null, 'open');
  };
  L.close = () => {
    const p = place();
    if (!p || p.dataset.closing) return;
    p.dataset.closing = '1';
    if (L.end) L.end();
    drag = null;
    const shown = L.src && onScreen(L.src);
    if (still()) { L.drop(); return; }
    L.tx = 0; L.ty = Math.round(L.ry / 180) * 180; rest();
    morph(p, shown ? L.src.getBoundingClientRect() : null, 'close');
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
/// matte with an edge shadow, with a light sheen only when [`Finish::of`] says the printing
/// shines. A drag tilts it, a double-faced card turns over when dragged far enough or by its Flip
/// button, and a clear tap on the dimmed screen calls `on_close`. The host keeps it mounted with
/// `closing` set for [`CARD_LIFT_MS`] after that, while it sets down. `style` goes on both
/// layers, for the host's overlay stacking. `full` draws it to fill most of the screen, as a
/// swipe card comes forward off its stack. The layer keeps the `image-preview-container` class,
/// which the keyboard guards and the flip key look for.
#[component]
pub fn CardLift(
    sd: ScryfallData,
    #[props(default)] face: usize,
    closing: bool,
    #[props(default)] style: Option<String>,
    #[props(default)] full: bool,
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

    let finish = Finish::of(&sd);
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
