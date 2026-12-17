// A mouse drags every sideways chip row (.chip-scroller) to scroll it. A
// press becomes a drag only once it moves past SLOP px sideways, so a plain
// click still picks a chip, and the click a drag ends on picks nothing.
// Touch and pen keep the browser's own scroll. While a drag runs the row
// carries .chip-dragging, for the grabbing cursor.
//
// The listeners sit on the window in the capture phase, so rows the router
// mounts later need no binding, and a row's own pointer handlers (a drawer's
// pull guard) can't hide the press. It guards itself so a second load does
// nothing.
(() => {
    if (window.__zwipeChipDrag) return;
    window.__zwipeChipDrag = true;

    const SLOP = 6;
    let press = null;
    let swallow = false;

    addEventListener("pointerdown", (e) => {
        swallow = false;
        if (e.pointerType !== "mouse" || e.button !== 0) return;
        const row = e.target.closest && e.target.closest(".chip-scroller");
        if (!row || row.scrollWidth <= row.clientWidth) return;
        press = { row, id: e.pointerId, x: e.clientX, from: row.scrollLeft, on: false };
    }, true);

    addEventListener("pointermove", (e) => {
        if (!press || e.pointerId !== press.id) return;
        const dx = e.clientX - press.x;
        if (!press.on) {
            if (Math.abs(dx) <= SLOP) return;
            press.on = true;
            press.row.classList.add("chip-dragging");
            getSelection()?.removeAllRanges();
        }
        e.preventDefault();
        press.row.scrollLeft = press.from - dx;
    }, true);

    const end = (e) => {
        if (!press || e.pointerId !== press.id) return;
        if (press.on) {
            press.row.classList.remove("chip-dragging");
            swallow = true;
        }
        press = null;
    };
    addEventListener("pointerup", end, true);
    addEventListener("pointercancel", end, true);

    addEventListener("click", (e) => {
        if (!swallow) return;
        swallow = false;
        e.preventDefault();
        e.stopPropagation();
    }, true);
})();
