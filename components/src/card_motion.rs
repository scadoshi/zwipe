//! Card motion shared by the lift and the dynamic swipe: reading a release as a flick, and the
//! path a thrown card flies off the screen on.
//!
//! [`MOTION_JS`] installs it once per page as `window.__zwipeMotion`. A gesture keeps a trail of
//! its pointer's recent moves with `note`; `flickOf` reads the trail at the release as a flick or
//! not. `throwPath` gives where a thrown card is at each moment of its flight, and `run` plays a
//! flight frame by frame.

use dioxus::prelude::*;

/// Installs `window.__zwipeMotion`, once per page.
///
/// - `note(d, e)` adds a pointer event to `d.trail`, keeping twice `WINDOW` ms of it.
/// - `flickOf(d, e)` reads the release `e` as a flick: moving at least `FLICK` px/s over the last
///   `WINDOW` ms of moves (from the one at or before that span starts, so a steady stroke reads
///   steady), at least `FLICK_PX` far, on a near-straight path, and still moving as it lets go.
///   It gives `{ vx, vy, speed }` or null.
/// - `throwPath(box, from, f, T)` gives `s => [x, y]`, where a card thrown at `f`'s velocity from
///   offset `from` is `s` seconds in, arcing down under `GRAVITY` px/s². `box` is the card's resting
///   center (`cx`, `cy`) and `half` its half diagonal. A push along the throw, growing from nothing,
///   carries it out through the edge it was thrown at by `T`, as a throw up that gravity would
///   bring back.
/// - `lean(r, x, y, most)` gives `{ rx, ry }`, the turn in degrees about each axis that leans a
///   card in the box `r` toward a pointer at `x`, `y`: up to `most` each way, at the box's edges,
///   and none at its center. The lift's hover and a deck stack's hover tilt both read it.
/// - `run(T, step, done)` calls `step(s)` each frame for `T` seconds, the first at once, then
///   `done()`; it returns a stop. A frame timestamp before the start counts as the start.
pub const MOTION_JS: &str = r"if (!window.__zwipeMotion) {
  const FLICK = 800, FLICK_PX = 36, WINDOW = 80, STRAIGHT = 0.85, GRAVITY = 3000;
  const M = window.__zwipeMotion = { WINDOW };
  M.note = (d, e) => {
    d.trail.push([e.timeStamp, e.clientX, e.clientY]);
    while (d.trail.length > 2 && e.timeStamp - d.trail[0][0] > WINDOW * 2) d.trail.shift();
  };
  M.lean = (r, x, y, most) => {
    const clamp = (v) => Math.max(-0.5, Math.min(0.5, v));
    return {
      rx: clamp((y - r.top) / Math.max(1, r.height) - 0.5) * 2 * most,
      ry: -clamp((x - r.left) / Math.max(1, r.width) - 0.5) * 2 * most,
    };
  };
  M.flickOf = (d, e) => {
    const tr = d.trail, [, lx, ly] = tr[tr.length - 1];
    if (e.clientX !== lx || e.clientY !== ly) M.note(d, e);
    const [t1, x1, y1] = tr[tr.length - 1];
    if (e.timeStamp - t1 > WINDOW / 2) return null;
    let i = tr.length - 1;
    while (i > 0 && t1 - tr[i][0] < WINDOW) i--;
    const s = tr.slice(i), [t0, x0, y0] = s[0], dt = (t1 - t0) / 1000;
    if (dt < 0.012) return null;
    const dx = x1 - x0, dy = y1 - y0, dist = Math.hypot(dx, dy);
    let path = 0;
    for (let i = 1; i < s.length; i++) path += Math.hypot(s[i][1] - s[i - 1][1], s[i][2] - s[i - 1][2]);
    const speed = dist / dt;
    if (speed < FLICK || dist < FLICK_PX || dist < STRAIGHT * path) return null;
    return { vx: dx / dt, vy: dy / dt, speed };
  };
  M.throwPath = (box, from, f, T) => {
    const { cx, cy, half } = box, ux = f.vx / f.speed, uy = f.vy / f.speed;
    const out = (at, u, size) => (u > 0 ? (size + half - at) / u : u < 0 ? (-half - at) / u : Infinity);
    const across = out(cx + from.x, ux, innerWidth) <= out(cy + from.y, uy, innerHeight);
    const past = ([x, y]) => (across ? (ux > 0 ? cx + x > innerWidth + half : cx + x < -half) : uy > 0 ? cy + y > innerHeight + half : cy + y < -half);
    const at = (push, s) => [from.x + f.vx * s + push * ux * s * s / 2, from.y + f.vy * s + (GRAVITY + push * uy) * s * s / 2];
    let push = 0;
    for (let i = 0; i < 16 && !past(at(push, T)); i++) push = push * 1.5 + 1000;
    return (s) => at(push, s);
  };
  M.run = (T, step, done) => {
    const t0 = performance.now();
    let raf = 0;
    const tick = (t) => {
      const s = Math.max(0, Math.min(T, (t - t0) / 1000));
      step(s);
      if (s < T) { raf = requestAnimationFrame(tick); return; }
      raf = 0;
      done();
    };
    tick(t0);
    return () => { if (raf) cancelAnimationFrame(raf); raf = 0; };
  };
}";

/// Installs [`MOTION_JS`] on the page, before anything that uses it.
pub fn use_card_motion() {
    use_hook(|| {
        document::eval(MOTION_JS);
    });
}
