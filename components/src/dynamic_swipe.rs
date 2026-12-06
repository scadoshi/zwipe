//! Dynamic swipe: the top card of a swipe stack moves like a card in the hand. It follows the
//! finger on both axes and turns in its plane as it goes, and a release throws it off the screen
//! in the direction thrown, on the lift's flight ([`MOTION_JS`](crate::MOTION_JS)).
//!
//! The gesture runs in [`SWIPE_JS`], on a stack whose root has the `dynamic-swipe` class and the
//! `data-dynamic-host` and `data-allowed` attributes from [`DynamicSwipe`]. It takes the top
//! card's pointer from the stack, so the stack's own drag never starts, and reports to Rust only
//! what the gesture came to ([`Gesture`]): a throw, which the stack plays as a swipe whose exiting
//! card carries the [`Throw`], or a tap, which the stack reads for its double tap. A release reads
//! as a direction by its angle, within [`SECTOR_DEG`] of an axis; between two is a dead zone,
//! which springs the card back, as does a direction the stack does not allow or a release that is
//! neither a flick nor [`COMMIT_PX`] from where it started. A down throw is the host's undo: the
//! card springs back and the stack is told.
//!
//! An exiting card with a throw (`dynamic-exit`, its `data-throw` from [`Throw::data`]) is flown by
//! the script from where the throw left it, at the throw's velocity, turning on as it goes, and
//! ends with an `animationend`, as a keyframe exit does. Reduced motion turns it all off: the stack
//! swipes as it always has.
//!
//! A mouse over the stack, with no button down, has the whole stack lean toward it: the root takes
//! the `dyn-hover` class and the pointer's offset from the top card's center as `--dyn-hx` and
//! `--dyn-hy`, each from -1 to 1, and the sheet lifts the top card a little, casts its shadow away
//! from the pointer and drifts the cards behind it the other way. A press, a touch or the pointer
//! leaving the stack ends it.

use std::sync::atomic::{AtomicU32, Ordering};

use dioxus::prelude::*;
use zwipe_core::domain::user::settings::SwipeStyle;
use zwipe_ui::stack::Direction;

use crate::swipe_stack::Swipe;

/// A release this far from where it started, in pixels, throws the card even when it is not a
/// flick: the stack's own commit distance.
pub(crate) const COMMIT_PX: f64 = crate::swipe_stack::COMMIT_PX;

/// How close to an axis, in degrees, a release must point to count as that direction.
pub(crate) const SECTOR_DEG: f64 = 35.0;

/// How fast a key or a dock button throws the card, in pixels per second.
const KEY_THROW: f64 = 1800.0;

/// Installs `window.__zwipeDynamic` once per page, then makes this eval a host the gesture reports
/// to (see the module docs). A host's stack root names it with `data-dynamic-host`. The report is
/// a [`Report`]: `[0, direction, x, y, rot, vx, vy, turn]` for a throw (directions in [`Swipe`]'s
/// order of left, right, up, down) and `[1, touch, x0, y0, x1, y1, 0, 0]` for a tap.
const SWIPE_JS: &str = r"if (!window.__zwipeDynamic) {
  const M = window.__zwipeMotion, S = window.__zwipeDynamic = { hosts: {} };
  // A drag turns the card TURN_PER_WIDTH degrees for each card width it goes, one way when it was
  // grabbed above its middle and the other below. A slow release past COMMIT_PX throws it at
  // THROW px/s. Its flight lasts FLY_MS, drawn from STEPS points on its path. A touch that
  // starts within EDGE px of the left edge is the system's back swipe, never a drag.
  const TURN_PER_WIDTH = 24, COMMIT_PX = __COMMIT__, SECTOR = __SECTOR__, THROW = 1400, FLY_MS = 420, TAP = 10, STEPS = 24, EDGE = 24;
  const DIRS = ['left', 'right', 'up', 'down'];
  const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
  const topOf = (t) => (t instanceof Element && !t.closest('button') ? t.closest('.dynamic-swipe > .swipe-stack-card.top') : null);
  // The direction a release points, or null in the dead zone between two.
  const sector = (x, y) => {
    const a = (Math.atan2(-y, x) * 180) / Math.PI;
    const near = (c) => Math.abs(((a - c + 540) % 360) - 180) <= SECTOR;
    return near(0) ? 'right' : near(90) ? 'up' : near(180) ? 'left' : near(-90) ? 'down' : null;
  };
  let drag = null, raf = 0, edge = false;
  const place = (root, x, y, rot) => {
    root.style.setProperty('--dyn-x', x.toFixed(1) + 'px');
    root.style.setProperty('--dyn-y', y.toFixed(1) + 'px');
    root.style.setProperty('--dyn-rot', rot.toFixed(2) + 'deg');
  };
  const draw = () => { raf = 0; if (drag) place(drag.root, drag.x, drag.y, drag.rot); };
  const spring = (root) => {
    root.classList.add('dyn-spring');
    place(root, 0, 0, 0);
    setTimeout(() => root.classList.remove('dyn-spring'), 320);
  };
  const tell = (root, report) => { const host = S.hosts[root.dataset.dynamicHost]; if (host) host(report); };
  // Every other handler on the page misses the top card's input while the gesture has it.
  for (const type of ['touchstart', 'touchmove', 'touchend', 'touchcancel', 'mousedown', 'mousemove', 'mouseup']) {
    addEventListener(type, (e) => {
      if (type === 'touchstart' && e.touches.length === 1) edge = e.touches[0].clientX < EDGE;
      if (!(drag || (!edge && topOf(e.target) && !still()))) return;
      e.stopPropagation();
      if (type === 'touchmove' && e.cancelable) e.preventDefault();
    }, { capture: true, passive: false });
  }
  addEventListener('pointerdown', (e) => {
    const el = topOf(e.target);
    if (!el || e.button !== 0 || still() || drag || e.clientX < EDGE) return;
    e.stopPropagation();
    el.setPointerCapture(e.pointerId);
    const r = el.getBoundingClientRect(), root = el.parentElement;
    root.classList.remove('dyn-spring');
    const turn = (TURN_PER_WIDTH / Math.max(1, el.offsetWidth)) * (e.clientY < r.top + r.height / 2 ? 1 : -1);
    drag = { el, root, id: e.pointerId, px: e.clientX, py: e.clientY, x: 0, y: 0, rot: 0, turn, touch: e.pointerType === 'touch', trail: [[e.timeStamp, e.clientX, e.clientY]] };
    unhover();
    // The hover tilt misses this press, so its lean comes off here.
    const face = el.querySelector('.flip-face');
    if (face) face.style.rotate = '';
  }, true);
  addEventListener('pointermove', (e) => {
    if (!drag || e.pointerId !== drag.id) return;
    e.stopPropagation();
    drag.x = e.clientX - drag.px; drag.y = e.clientY - drag.py; drag.rot = drag.x * drag.turn;
    M.note(drag, e);
    if (!raf) raf = requestAnimationFrame(draw);
  }, true);
  const release = (e) => {
    if (!drag || e.pointerId !== drag.id) return;
    e.stopPropagation();
    const d = drag, up = e.type === 'pointerup';
    drag = null;
    // A cancelled press was never let go: the card springs back and nothing is thrown or tapped.
    if (!up) { spring(d.root); return; }
    d.x = e.clientX - d.px; d.y = e.clientY - d.py; d.rot = d.x * d.turn;
    const dist = Math.hypot(d.x, d.y);
    if (up && dist < TAP) { place(d.root, 0, 0, 0); tell(d.root, [1, d.touch ? 1 : 0, d.px, d.py, e.clientX, e.clientY, 0, 0]); return; }
    const f = up ? M.flickOf(d, e) : null;
    const v = f ? [f.vx, f.vy] : dist >= COMMIT_PX ? [d.x, d.y] : null;
    const dir = v && sector(v[0], v[1]);
    if (!dir || !(d.root.dataset.allowed || '').split(' ').includes(dir)) { spring(d.root); return; }
    if (dir === 'down') { spring(d.root); tell(d.root, [0, 3, 0, 0, 0, 0, 0, 0]); return; }
    const vx = f ? f.vx : (d.x / dist) * THROW, vy = f ? f.vy : (d.y / dist) * THROW;
    // The thrown card flies at once, from where it was let go; the stack's exiting card takes
    // the flight over at the same moment of it. The next card comes up at rest.
    d.el.style.translate = d.x.toFixed(1) + 'px ' + d.y.toFixed(1) + 'px';
    d.el.style.rotate = d.rot.toFixed(2) + 'deg';
    if (!still()) {
      const frames = path(d.el, d.x, d.y, d.rot, vx, vy, d.turn), start = document.timeline.currentTime;
      flight = { frames, start, anim: play(d.el, frames, start) };
    }
    place(d.root, 0, 0, 0);
    tell(d.root, [0, DIRS.indexOf(dir), d.x, d.y, d.rot, vx, vy, d.turn]);
  };
  addEventListener('pointerup', release, true);
  addEventListener('pointercancel', release, true);
  // The keyframes of a flight for `el`, standing x, y off its rest and turned rot, thrown at vx, vy.
  const path = (el, x, y, rot, vx, vy, turn) => {
    const r = el.getBoundingClientRect(), speed = Math.hypot(vx, vy);
    const box = { cx: r.left + r.width / 2 - x, cy: r.top + r.height / 2 - y, half: Math.hypot(el.offsetWidth, el.offsetHeight) / 2 + 8 };
    const T = FLY_MS / 1000, at = M.throwPath(box, { x, y }, { vx, vy, speed }, T), frames = [];
    for (let i = 0; i <= STEPS; i++) {
      const [px, py] = at((T * i) / STEPS);
      frames.push({ translate: px.toFixed(1) + 'px ' + py.toFixed(1) + 'px', rotate: (rot + (px - x) * turn).toFixed(2) + 'deg' });
    }
    return frames;
  };
  // A flight runs as an animation, which the compositor keeps moving while the page is busy
  // drawing the stack's next card.
  const play = (el, frames, start) => {
    const a = el.animate(frames, { duration: FLY_MS, fill: 'forwards' });
    a.startTime = start;
    return a;
  };
  // The flight a release started, until its exiting card takes it over. The thrown card's own
  // animation stops then.
  let flight = null;
  // An exiting card with a throw flies on from it, and ends as a keyframe exit would.
  const fly = (el) => {
    if (el.dataset.flying) return;
    el.dataset.flying = '1';
    const [x, y, rot, vx, vy, turn] = el.dataset.throw.split(' ').map(Number);
    const end = () => el.dispatchEvent(new AnimationEvent('animationend', { bubbles: true }));
    const now = document.timeline.currentTime, taken = flight, age = taken ? now - taken.start : Infinity;
    flight = null;
    if (taken) taken.anim.cancel();
    if (still() || !Math.hypot(vx, vy)) { end(); return; }
    // The exiting card of the throw just let go goes on with its flight; one that came after the
    // flight was over has already gone.
    if (age < FLY_MS) { play(el, taken.frames, taken.start).onfinish = end; return; }
    if (age < 1000) { end(); return; }
    play(el, path(el, x, y, rot, vx, vy, turn), now).onfinish = end;
  };
  new MutationObserver((records) => {
    for (const r of records) for (const n of r.addedNodes) {
      if (!(n instanceof Element)) continue;
      if (n.matches('.dynamic-exit')) fly(n);
      n.querySelectorAll('.dynamic-exit').forEach(fly);
    }
  }).observe(document.documentElement, { childList: true, subtree: true });
  let hovered = null;
  const unhover = () => {
    if (!hovered) return;
    hovered.classList.remove('dyn-hover');
    hovered.style.removeProperty('--dyn-hx');
    hovered.style.removeProperty('--dyn-hy');
    hovered = null;
  };
  document.addEventListener('pointermove', (e) => {
    const root = e.pointerType === 'mouse' && !e.buttons && !drag && e.target instanceof Element ? e.target.closest('.dynamic-swipe') : null;
    if (root !== hovered) unhover();
    const top = root && root.querySelector(':scope > .swipe-stack-card.top .flip-face');
    if (!top) return;
    const r = top.getBoundingClientRect(), clamp = (v) => Math.max(-1, Math.min(1, v));
    if (!r.width || !r.height) return;
    hovered = root;
    root.classList.add('dyn-hover');
    root.style.setProperty('--dyn-hx', clamp((e.clientX - r.left - r.width / 2) / (r.width / 2)).toFixed(3));
    root.style.setProperty('--dyn-hy', clamp((e.clientY - r.top - r.height / 2) / (r.height / 2)).toFixed(3));
  }, { passive: true });
  document.addEventListener('pointerdown', unhover, true);
  document.documentElement.addEventListener('pointerleave', unhover);
}
window.__zwipeDynamic.hosts[__HOST__] = (report) => dioxus.send(report);";

/// Where a thrown card was let go and how fast it was going: its offset and in-plane turn from
/// rest, its velocity in pixels per second, and the degrees it turns for each pixel it moves
/// across.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Throw {
    /// Horizontal offset from rest, px.
    pub x: f64,
    /// Vertical offset from rest, px.
    pub y: f64,
    /// Turn from rest, degrees.
    pub rot: f64,
    /// Horizontal velocity, px/s.
    pub vx: f64,
    /// Vertical velocity, px/s.
    pub vy: f64,
    /// Degrees of turn for each px across.
    pub turn: f64,
}

impl Throw {
    /// A key or dock button's throw: from rest, straight along `swipe`. Down, the undo, never flies.
    #[must_use]
    pub fn from_rest(swipe: Swipe) -> Self {
        let (vx, vy) = match swipe {
            Swipe::Left => (-KEY_THROW, 0.0),
            Swipe::Right => (KEY_THROW, 0.0),
            Swipe::Up => (0.0, -KEY_THROW),
            Swipe::Down => (0.0, 0.0),
        };
        Self {
            vx,
            vy,
            ..Self::default()
        }
    }

    /// The exiting card's style: where the throw left it, for the flight to pick up.
    #[must_use]
    pub fn style(&self) -> String {
        format!(
            "z-index: 100; translate: {}px {}px; rotate: {}deg;",
            self.x, self.y, self.rot
        )
    }

    /// The exiting card's `data-throw`, which the flight reads.
    #[must_use]
    pub fn data(&self) -> String {
        format!(
            "{} {} {} {} {} {}",
            self.x, self.y, self.rot, self.vx, self.vy, self.turn
        )
    }
}

/// How a card flying off the stack draws: its class, its style and its `data-throw`. A throw flies
/// on its own flight from where the throw left it; otherwise the side's keyframe exit departs from
/// where the card was let go, never clipping back to rest first.
#[derive(Debug, Clone, PartialEq)]
pub struct ExitLook {
    /// The exit's class: `dynamic-exit` for a throw, else the side's keyframe.
    pub class: &'static str,
    /// The card's style at the start of its exit.
    pub style: String,
    /// The throw the flight reads, for a throw only.
    pub throw: Option<String>,
}

impl ExitLook {
    /// A card let go at (`x`, `y`) px from rest, turned `rot` degrees, leaving on `throw` or by
    /// `side`'s keyframe; `None` for the undo, which has no exit of its own.
    #[must_use]
    pub fn new(throw: Option<Throw>, side: Option<Direction>, x: f64, y: f64, rot: f64) -> Self {
        let class = match (throw, side) {
            (Some(_), _) => "dynamic-exit",
            (None, Some(Direction::Left)) => "card-stack-exit-left",
            (None, Some(Direction::Right)) => "card-stack-exit-right",
            (None, Some(Direction::Up)) => "card-stack-exit-up",
            (None, None) => "",
        };
        // The keyframes read these custom properties for their `from` frame.
        let style = throw.map_or_else(
            || {
                format!(
                    "z-index: 100; --exit-from-x: {x}px; --exit-from-y: {y}px; --exit-from-rot: {rot}deg;"
                )
            },
            |t| t.style(),
        );
        Self {
            class,
            style,
            throw: throw.map(|t| t.data()),
        }
    }
}

/// What a dynamic gesture on the top card came to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gesture {
    /// Thrown in a direction the stack allows. Down is the undo, with a throw at rest.
    Thrown(Swipe, Throw),
    /// A tap: where it pressed and let go, and whether by touch.
    Tapped {
        /// Where it pressed.
        from: (f64, f64),
        /// Where it let go.
        to: (f64, f64),
        /// Whether it was a touch.
        touch: bool,
    },
}

/// The script's report: a kind, a direction or touch flag, then six numbers (see [`SWIPE_JS`]).
type Report = (u8, u8, f64, f64, f64, f64, f64, f64);

impl Gesture {
    /// Reads the script's report; an unknown kind or direction is `None`.
    fn read((kind, flag, n0, n1, n2, n3, n4, n5): Report) -> Option<Self> {
        match kind {
            0 => {
                let swipe = match flag {
                    0 => Swipe::Left,
                    1 => Swipe::Right,
                    2 => Swipe::Up,
                    3 => Swipe::Down,
                    _ => return None,
                };
                let throw = Throw {
                    x: n0,
                    y: n1,
                    rot: n2,
                    vx: n3,
                    vy: n4,
                    turn: n5,
                };
                Some(Self::Thrown(swipe, throw))
            }
            1 => Some(Self::Tapped {
                from: (n0, n1),
                to: (n2, n3),
                touch: flag == 1,
            }),
            _ => None,
        }
    }
}

/// A stack's dynamic swipe, from [`use_dynamic_swipe`]: what its root carries.
#[derive(Debug, Clone, PartialEq)]
pub struct DynamicSwipe {
    /// Whether dynamic is on: asked for, and motion not reduced.
    pub on: bool,
    /// The root's `data-dynamic-host`.
    pub host: u32,
}

impl DynamicSwipe {
    /// The root's `data-allowed`: the directions a throw may take.
    #[must_use]
    pub fn allowed(allowed: &[Swipe]) -> String {
        allowed
            .iter()
            .map(|s| match s {
                Swipe::Left => "left",
                Swipe::Right => "right",
                Swipe::Up => "up",
                Swipe::Down => "down",
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// The user's swipe style, which each client provides once above its screens from its own
/// session. The card motion that follows the style (swipe stacks, focus strips) reads it; with
/// none provided it is [`SwipeStyle::Dynamic`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwipeStyleSetting(pub Memo<SwipeStyle>);

/// The provided swipe style ([`SwipeStyleSetting`]), read again on each render; with none
/// provided, the default, [`SwipeStyle::Dynamic`].
pub(crate) fn use_swipe_style() -> SwipeStyle {
    try_use_context::<SwipeStyleSetting>()
        .map_or_else(SwipeStyle::default, |SwipeStyleSetting(style)| style())
}

/// The next host's number, one per stack, so each stack hears its own gestures.
static NEXT_HOST: AtomicU32 = AtomicU32::new(1);

/// Turns dynamic on for a stack when the signed-in user's swipe style is
/// [`SwipeStyle::Dynamic`] (signed out, the default, Dynamic) and motion is not reduced, calling
/// `on_gesture` with what each gesture on its top card comes to. Call it every render.
pub fn use_dynamic_swipe(on_gesture: Callback<Gesture>) -> DynamicSwipe {
    crate::use_card_motion();
    let style = use_swipe_style();
    let reduced = crate::media::use_media("(prefers-reduced-motion: reduce)".to_owned());
    let host = use_hook(|| NEXT_HOST.fetch_add(1, Ordering::Relaxed));
    use_hook(move || {
        let script = SWIPE_JS
            .replace("__COMMIT__", &COMMIT_PX.to_string())
            .replace("__SECTOR__", &SECTOR_DEG.to_string())
            .replace("__HOST__", &host.to_string());
        spawn(async move {
            let mut eval = document::eval(&script);
            while let Ok(report) = eval.recv::<Report>().await {
                if let Some(gesture) = Gesture::read(report) {
                    on_gesture.call(gesture);
                }
            }
        });
    });
    // The stack's gestures go to its host while it is mounted, and nowhere once it goes.
    use_drop(move || {
        document::eval(&format!(
            "if (window.__zwipeDynamic) delete window.__zwipeDynamic.hosts[{host}];"
        ));
    });
    DynamicSwipe {
        on: style == SwipeStyle::Dynamic && !reduced(),
        host,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_keyframe_exit_departs_from_where_the_card_was_let_go() {
        let look = ExitLook::new(None, Some(Direction::Left), -40.0, 5.0, -3.0);
        assert_eq!(look.class, "card-stack-exit-left");
        assert!(
            look.style
                .contains("--exit-from-x: -40px; --exit-from-y: 5px; --exit-from-rot: -3deg;"),
            "{}",
            look.style
        );
        assert_eq!(look.throw, None);
    }

    #[test]
    fn a_throw_flies_on_its_own_flight() {
        let throw = Throw::from_rest(Swipe::Right);
        let look = ExitLook::new(Some(throw), Some(Direction::Right), 0.0, 0.0, 0.0);
        assert_eq!(look.class, "dynamic-exit");
        assert_eq!(look.style, throw.style());
        assert_eq!(look.throw, Some(throw.data()));
    }

    /// Only a free mouse leans the stack, a press ends it, and the sheet drifts the cards behind
    /// against the pointer.
    #[test]
    fn only_a_free_mouse_leans_the_stack() {
        assert!(SWIPE_JS.contains("e.pointerType === 'mouse' && !e.buttons && !drag"));
        assert!(SWIPE_JS.contains("document.addEventListener('pointerdown', unhover, true);"));
        let sheet = include_str!("../assets/screens/screens-a.css");
        assert!(
            sheet.contains(
                "translate: calc(var(--dyn-hx, 0) * -4px) calc(var(--dyn-hy, 0) * -4px);"
            )
        );
    }

    /// A cancel (a system gesture, an alert) springs the card back before any distance or flick
    /// is read, so only a release throws or taps.
    #[test]
    fn a_cancelled_press_springs_back_and_never_throws() {
        let (_, release) = SWIPE_JS
            .split_once("const release = (e) => {")
            .unwrap_or_else(|| panic!("the release handler"));
        let cancel = release
            .find("if (!up) { spring(d.root); return; }")
            .unwrap_or_else(|| panic!("a cancel springs back: {release}"));
        let distance = release
            .find("const dist = Math.hypot(d.x, d.y);")
            .unwrap_or_else(|| panic!("the release measures the drag"));
        assert!(cancel < distance, "a cancel returns before the throw math");
        assert!(SWIPE_JS.contains("addEventListener('pointercancel', release, true);"));
    }

    #[test]
    fn a_report_reads_as_a_throw_or_a_tap() {
        assert_eq!(
            Gesture::read((0, 2, 1.0, -90.0, 0.5, 10.0, -1500.0, 0.07)),
            Some(Gesture::Thrown(
                Swipe::Up,
                Throw {
                    x: 1.0,
                    y: -90.0,
                    rot: 0.5,
                    vx: 10.0,
                    vy: -1500.0,
                    turn: 0.07
                }
            ))
        );
        assert_eq!(
            Gesture::read((1, 1, 5.0, 6.0, 7.0, 8.0, 0.0, 0.0)),
            Some(Gesture::Tapped {
                from: (5.0, 6.0),
                to: (7.0, 8.0),
                touch: true
            })
        );
        assert_eq!(Gesture::read((0, 9, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)), None);
    }

    #[test]
    fn a_key_throw_leaves_from_rest_along_its_direction() {
        let up = Throw::from_rest(Swipe::Up);
        assert_eq!((up.x, up.y, up.vx), (0.0, 0.0, 0.0));
        assert!(up.vy < 0.0);
        assert_eq!(Throw::from_rest(Swipe::Down).vx, 0.0);
    }

    /// A release throws the card at once, as an animation the compositor keeps running while the
    /// page draws the next card, and the stack's exiting card goes on with that same animation from
    /// the moment it reached, the thrown card's own stopping.
    #[test]
    fn a_throw_flies_from_its_release_without_a_stop() {
        let (_, release) = SWIPE_JS
            .split_once("const release = (e) => {")
            .unwrap_or_else(|| panic!("the release handler"));
        let release = release.split_once("\n  };").map_or("", |(body, _)| body);
        let flies = release
            .find("flight = { frames, start, anim: play(d.el, frames, start) };")
            .unwrap_or_else(|| panic!("the release starts the flight: {release}"));
        let told = release
            .find("tell(d.root, [0, DIRS.indexOf(dir)")
            .unwrap_or_else(|| panic!("the release tells the stack"));
        assert!(flies < told, "the card is flying before the stack hears");
        assert!(SWIPE_JS.contains("el.animate(frames, { duration: FLY_MS, fill: 'forwards' })"));
        let (_, fly) = SWIPE_JS
            .split_once("const fly = (el) => {")
            .unwrap_or_else(|| panic!("the exiting card's flight"));
        assert!(fly.contains("if (taken) taken.anim.cancel();"), "{fly}");
        assert!(
            fly.contains("play(el, taken.frames, taken.start).onfinish = end;"),
            "the same flight, from the same start: {fly}"
        );
        assert!(
            !SWIPE_JS.contains("M.run("),
            "no flight drawn frame by frame"
        );
    }

    /// A touch that starts at the screen's left edge is the system's back swipe: the gesture never
    /// takes it, and the card's box takes no pointer outside the card.
    #[test]
    fn the_left_edge_and_the_gutters_stay_the_page_s() {
        assert!(SWIPE_JS.contains("edge = e.touches[0].clientX < EDGE;"));
        assert!(
            SWIPE_JS.contains("if (!(drag || (!edge && topOf(e.target) && !still()))) return;")
        );
        assert!(SWIPE_JS.contains("drag || e.clientX < EDGE) return;"));
        for css in [
            include_str!("../assets/screens/screens-a.css"),
            include_str!("../../zwiper-web/assets/sheets/07-screens.css"),
        ] {
            assert!(css.contains(".swipe-stack-card.top > * {\n    pointer-events: auto;"));
            assert!(!css.contains(".swipe-stack-card.top {\n    pointer-events: auto;"));
            assert!(
                css.contains(
                    ".dynamic-swipe > .swipe-stack-card.top > * {\n    touch-action: none;"
                )
            );
        }
    }
}
