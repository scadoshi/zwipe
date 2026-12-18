// The on-screen keyboard. While a text field has focus and the viewport has
// shrunk under it (Android shrinks the page, iOS the visual viewport), the
// root carries `keyboard-up`, which hides the floating docks, and the field
// scrolls into view inside its own box if it sits under the keyboard or the
// header, while the page and a drawer hold still. The
// viewport's height with nothing focused is the reference, taken afresh
// whenever no field has focus, so a rotation resets it. When the keyboard
// goes down, the screen's content scrolls back to where it was when the
// first field took focus, which brings back the header that slid up with
// that scroll, so nothing stays shifted. A keyboard that goes down under a
// field that keeps focus (iOS's Done bar, Android's Back) counts as leaving
// the field, so it is blurred and a form hears its blur. It guards itself so
// a second load does nothing.
(() => {
    if (window.__zwipeKeyboard) return;
    window.__zwipeKeyboard = true;
    const viewport = window.visualViewport;
    // How much the viewport has to shrink to count as a keyboard.
    const KEYBOARD_PX = 120;
    // Room kept clear above a revealed field, for the header.
    const HEADER_PX = 64;
    // How long after a field takes focus its screen is placed from the
    // scroll it had before, while the keyboard and the browser settle.
    const SETTLE_MS = 800;
    const FIELD =
        'input:not([type="checkbox"]):not([type="radio"]):not([type="button"]):not([type="submit"]):not([type="range"]), textarea, select, [contenteditable="true"]';
    const height = () => (viewport ? viewport.height : window.innerHeight);
    const focusedField = () => {
        const el = document.activeElement;
        return el && el.matches && el.matches(FIELD) ? el : null;
    };
    let resting = height();
    // The focused field's screen content and its scroll from before the
    // keyboard, until no field has focus.
    let held = null;
    // Whether the keyboard was up at the last update, and the width it came up at, so a
    // rotation is not read as the keyboard going down.
    let wasUp = false;
    let upWidth = 0;

    // The box a field scrolls in: its nearest ancestor inside `root` that
    // scrolls, else null.
    const scrollerIn = (field, root) => {
        for (let el = field.parentElement; el && root.contains(el) && el !== root; el = el.parentElement) {
            const y = getComputedStyle(el).overflowY;
            if ((y === "auto" || y === "scroll") && el.scrollHeight > el.clientHeight) return el;
        }
        return null;
    };

    // A field scrolls inside its own box only (a drawer's body, a screen's
    // content): in a drawer near the top of what shows of it, so its matches
    // have room under it; in a screen just clear of the keyboard and the
    // header. The page itself
    // holds still: while the keyboard is up, any scroll the focus gave the
    // window is taken back, which keeps a drawer's top and the header out
    // from under the status bar.
    const reveal = () => {
        const field = focusedField();
        if (!field) return;
        const sheet = field.closest(".bottom-sheet");
        const up = height() < resting - KEYBOARD_PX;
        if (up && (window.scrollX || window.scrollY)) window.scrollTo(0, 0);
        const top = viewport ? viewport.offsetTop : 0;
        const box = scrollerIn(field, sheet || document.documentElement);
        if (!box) {
            if (sheet) return;
            const rect = field.getBoundingClientRect();
            if (rect.top < top + HEADER_PX || rect.bottom > top + height() - 8) {
                field.scrollIntoView({ block: "center", behavior: "smooth" });
            }
            return;
        }
        const shown = box.getBoundingClientRect();
        const from = Math.max(shown.top, top + (sheet ? 0 : HEADER_PX));
        const to = Math.min(shown.bottom, top + height() - 8);
        const rect = field.getBoundingClientRect();
        // In a screen the content moves only as far as clears the field of the
        // keyboard, so the rest of the screen keeps its place; its matches
        // open above it when there is more room there. Just after the focus
        // that is measured from the scroll before it, so the browser's own
        // jump to the field (iOS centers it, header and all) is taken back.
        if (!sheet && held && held.area === box && performance.now() - held.at < SETTLE_MS) {
            const shift = box.scrollTop - held.top;
            const bottom = rect.bottom + shift;
            const want = held.top + Math.max(0, bottom - to + 8);
            if (Math.abs(box.scrollTop - want) > 1) box.scrollTo({ top: want, behavior: "smooth" });
            return;
        }
        if (rect.top >= from + 8 && rect.bottom <= to) return;
        if (!sheet && rect.top >= from + 8) {
            box.scrollBy({ top: rect.bottom - to + 8, behavior: "smooth" });
            return;
        }
        box.scrollBy({ top: rect.top - from - 16, behavior: "smooth" });
    };

    const update = () => {
        const field = focusedField();
        if (!field) resting = height();
        const up = Boolean(field) && height() < resting - KEYBOARD_PX;
        const width = viewport ? viewport.width : window.innerWidth;
        if (field && wasUp && !up && width === upWidth) field.blur();
        wasUp = up;
        if (up) upWidth = width;
        document.documentElement.classList.toggle("keyboard-up", up);
        if (up) reveal();
        if (!field && held) {
            const { area, top } = held;
            held = null;
            if (area.isConnected && area.scrollTop !== top) area.scrollTo({ top });
        }
    };

    (viewport || window).addEventListener("resize", update);
    document.addEventListener("focusin", () => {
        const field = focusedField();
        const area = field && !held ? field.closest(".screen-content") : null;
        if (area) held = { area, top: area.scrollTop, at: performance.now() };
        update();
        // After the keyboard has come up and the page has settled.
        setTimeout(() => {
            update();
            reveal();
        }, 300);
    });
    document.addEventListener("focusout", () => setTimeout(update, 100));
})();
