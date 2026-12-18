// A mouse drags every sideways chip row (.chip-scroller) to scroll it, and it
// moves like a trackpad or a finger would. A press becomes a drag only once
// it moves past SLOP px sideways, so a plain click still picks a chip, and the
// click a drag ends on picks nothing. Touch and pen keep the browser's own
// scroll. While a drag runs the row carries .chip-dragging, for the grabbing
// cursor.
//
// Letting go of a fast drag flings the row: it keeps the pointer's speed and
// slows by friction. Past either end the row rubber-bands: a drag past the
// edge moves less the further it goes, up to a cap of MAX_STRETCH px, and a fling that hits the end
// overshoots a little, then both spring back. The overshoot is a translate on
// the row's children (the --chip-overscroll length, set while the row carries
// .chip-bouncing), so scrollLeft never leaves its range and the edge fades
// keep reading the real scroll. A new press or a wheel stops a fling; a
// bounce always finishes, and a press during one picks the stretch up where
// it is. Reduced motion has neither: the row stops on release and stops hard
// at the ends.
//
// The listeners sit on the window in the capture phase, so rows the router
// mounts later need no binding, and a row's own pointer handlers (a drawer's
// pull guard) can't hide the press. It guards itself so a second load does
// nothing.
(() => {
    if (window.__zwipeChipDrag) return;
    window.__zwipeChipDrag = true;

    const SLOP = 6;
    // Pointer moves this recent (ms) set the release speed, and a pause of
    // STOP_MS before letting go means the hand had stopped.
    const SAMPLE_MS = 100;
    const STOP_MS = 75;
    // Friction: speed falls by e every FRICTION_MS, so a fling glides about
    // speed * FRICTION_MS px in all.
    const FRICTION_MS = 325;
    const MAX_SPEED = 6;
    const MIN_SPEED = 0.02;
    // The most a held drag stretches the row past an end, in px. The band
    // firms up toward it and never reaches it.
    const MAX_STRETCH = 80;
    // How far the first px of a drag moves the row: the band starts at
    // MAX_STRETCH / STRETCH_REACH of the finger's travel and tails off.
    const STRETCH_REACH = 160;
    // The spring: critically damped, so a full stretch settles in about
    // 0.5 s (7.5 / SPRING_RATE ms).
    const SPRING_RATE = 1 / 65;
    // The furthest a fling overshoots, in px.
    const MAX_OVERSHOOT = 48;

    const still = matchMedia("(prefers-reduced-motion: reduce)");
    const range = (row) => row.scrollWidth - row.clientWidth;

    // Per row: the overshoot now (px, positive when pulled past the start)
    // and the frame loop moving it, if any.
    const motion = new WeakMap();
    const stateOf = (row) => {
        let s = motion.get(row);
        if (!s) {
            s = { offset: 0, frame: 0, kind: null };
            motion.set(row, s);
        }
        return s;
    };

    const setOffset = (row, s, offset) => {
        s.offset = Math.abs(offset) < 0.5 ? 0 : offset;
        if (s.offset === 0) {
            row.classList.remove("chip-bouncing");
            row.style.removeProperty("--chip-overscroll");
        } else {
            row.style.setProperty("--chip-overscroll", `${s.offset.toFixed(2)}px`);
            row.classList.add("chip-bouncing");
        }
    };

    const stop = (row, s) => {
        cancelAnimationFrame(s.frame);
        s.frame = 0;
        s.kind = null;
    };

    // The band: a drag `past` px beyond the edge shows as less, rising
    // steeply at first and flattening toward MAX_STRETCH. Strictly increasing,
    // always below the cap.
    const rubber = (past) => (MAX_STRETCH * past) / (past + STRETCH_REACH);
    const unrubber = (shown) => (STRETCH_REACH * shown) / (MAX_STRETCH - shown);

    // Springs the overshoot from `from` (px) with `speed` (px/ms) back to 0.
    const spring = (row, s, from, speed) => {
        stop(row, s);
        s.kind = "spring";
        const t0 = performance.now();
        const tick = (now) => {
            // A frame's time can come from just before the call that started it.
            const t = Math.max(0, now - t0);
            const x = (from + (speed + SPRING_RATE * from) * t) * Math.exp(-SPRING_RATE * t);
            // Critically damped, it can't cross zero and come back: once it
            // reaches the edge, or has gone quiet, it's done.
            if ((from !== 0 && Math.sign(x) !== Math.sign(from)) || (t > 40 && Math.abs(x) < 0.5)) {
                setOffset(row, s, 0);
                stop(row, s);
                return;
            }
            setOffset(row, s, x);
            s.frame = requestAnimationFrame(tick);
        };
        s.frame = requestAnimationFrame(tick);
    };

    // Glides on at `speed` (px/ms of scrollLeft), slowing by friction; at an
    // end the speed left over becomes the bounce.
    const fling = (row, s, speed) => {
        stop(row, s);
        s.kind = "fling";
        let pos = row.scrollLeft;
        let last = performance.now();
        const tick = (now) => {
            const dt = Math.min(Math.max(0, now - last), 32);
            last = Math.max(last, now);
            speed *= Math.exp(-dt / FRICTION_MS);
            pos += speed * dt;
            const max = range(row);
            if (pos <= 0 || pos >= max) {
                row.scrollLeft = pos <= 0 ? 0 : max;
                // Overshoot grows with the speed but tops out at MAX_OVERSHOOT:
                // the peak of x = v t e^(-rt) is v / (r e).
                const v = Math.min(Math.abs(speed), MAX_OVERSHOOT * SPRING_RATE * Math.E);
                spring(row, s, 0, pos <= 0 ? v : -v);
                return;
            }
            row.scrollLeft = pos;
            if (Math.abs(speed) < MIN_SPEED) {
                stop(row, s);
                return;
            }
            s.frame = requestAnimationFrame(tick);
        };
        s.frame = requestAnimationFrame(tick);
    };

    let press = null;
    let swallow = false;

    addEventListener("pointerdown", (e) => {
        swallow = false;
        const row = e.target.closest && e.target.closest(".chip-scroller");
        if (!row) return;
        const s = stateOf(row);
        // A press stops a fling where it is, the way a finger does; the click
        // that ends it picks nothing.
        if (s.kind === "fling") {
            stop(row, s);
            swallow = e.pointerType === "mouse";
        }
        if (e.pointerType !== "mouse" || e.button !== 0) return;
        if (range(row) <= 0) return;
        // Pressing mid-bounce keeps the stretch: the drag starts from the
        // spot past the edge that would show this much.
        let from = row.scrollLeft;
        if (s.kind === "spring") {
            stop(row, s);
            const past = unrubber(Math.min(Math.abs(s.offset), MAX_STRETCH - 1));
            from = s.offset > 0 ? -past : range(row) + past;
        }
        press = { row, s, id: e.pointerId, x: e.clientX, from, on: false, moves: [] };
    }, true);

    addEventListener("pointermove", (e) => {
        if (!press || e.pointerId !== press.id) return;
        const dx = e.clientX - press.x;
        if (!press.on) {
            if (Math.abs(dx) <= SLOP && press.s.offset === 0) return;
            press.on = true;
            press.row.classList.add("chip-dragging");
            getSelection()?.removeAllRanges();
        }
        e.preventDefault();
        const { row, s } = press;
        const want = press.from - dx;
        const max = range(row);
        row.scrollLeft = Math.min(Math.max(want, 0), max);
        const past = want < 0 ? -want : want > max ? want - max : 0;
        const shown = still.matches ? 0 : rubber(past);
        setOffset(row, s, want < 0 ? shown : -shown);
        press.moves.push([e.timeStamp, e.clientX]);
        while (press.moves.length > 2 && e.timeStamp - press.moves[0][0] > SAMPLE_MS) press.moves.shift();
    }, true);

    // The pointer's speed over its last few moves, px/ms, 0 if it had stopped.
    const releaseSpeed = (p, at) => {
        const m = p.moves;
        if (m.length < 2 || at - m[m.length - 1][0] > STOP_MS) return 0;
        const dt = m[m.length - 1][0] - m[0][0];
        if (dt <= 0) return 0;
        const v = (m[m.length - 1][1] - m[0][1]) / dt;
        return Math.max(-MAX_SPEED, Math.min(MAX_SPEED, v));
    };

    const end = (e) => {
        if (!press || e.pointerId !== press.id) return;
        const { row, s } = press;
        if (press.on) {
            row.classList.remove("chip-dragging");
            swallow = true;
            if (still.matches) {
                setOffset(row, s, 0);
            } else if (s.offset !== 0) {
                spring(row, s, s.offset, 0);
            } else if (e.type === "pointerup") {
                const v = -releaseSpeed(press, e.timeStamp);
                if (Math.abs(v) > MIN_SPEED * 5) fling(row, s, v);
            }
        } else if (s.offset !== 0) {
            spring(row, s, s.offset, 0);
        }
        press = null;
    };
    addEventListener("pointerup", end, true);
    addEventListener("pointercancel", end, true);

    // A wheel or trackpad scroll takes over from a fling.
    addEventListener("wheel", (e) => {
        const row = e.target.closest && e.target.closest(".chip-scroller");
        if (!row) return;
        const s = motion.get(row);
        if (s && s.kind === "fling") stop(row, s);
    }, { capture: true, passive: true });

    addEventListener("click", (e) => {
        if (!swallow) return;
        swallow = false;
        e.preventDefault();
        e.stopPropagation();
    }, true);
})();
