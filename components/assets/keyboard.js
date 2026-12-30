// The on-screen keyboard. While a text field has focus and the viewport has
// shrunk under it (Android shrinks the page, iOS the visual viewport), the
// root carries `keyboard-up`, which hides the floating docks, and the field
// scrolls into view inside its own box if it sits under the keyboard or the
// header, while the page and a drawer hold still. A box too near its end to
// scroll that far gets the missing room under it while the keyboard is up, and
// a box of lines taller than what shows is held to it, its cursor in view. The
// viewport's height with nothing focused is the reference, taken afresh
// whenever no field has focus, so a rotation resets it. When the keyboard
// goes down, the screen's content scrolls back to where it was when the
// first field took focus, which brings back the header that slid up with
// that scroll, so nothing stays shifted. A reader who has scrolled the screen
// since then keeps it where they put it. A keyboard that goes down under a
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
    // keyboard, until no field has focus. `placed` once the reader scrolls it.
    let held = null;
    // Whether a finger has moved since a field took focus or the script last
    // scrolled a box: a scroll after that is the reader's, momentum included.
    let dragged = false;
    // Whether the keyboard was up at the last update, and the width it came up at, so a
    // rotation is not read as the keyboard going down.
    let wasUp = false;
    let upWidth = 0;
    // The box given room under its end while the keyboard is up.
    let roomy = null;
    // The box of lines held to a height while the keyboard is up, and the
    // height it had before.
    let fitted = null;
    // The screen lifted clear of the keyboard, until it goes down.
    let lifted = null;
    // When a field last took focus, until the reader touches the page: a
    // window that moves in between was moved by the browser, not by them.
    let focusedAt = 0;
    // Whether a finger is down, and the wait for a moved window to come to rest.
    let touching = false;
    let settling = 0;

    // The top of what shows, in the coordinates the boxes are measured in.
    // Not `offsetTop`: when iOS moves the whole window for the keyboard, the
    // boxes have already moved with it and `offsetTop` counts the move again.
    const shownTop = () => (viewport ? viewport.pageTop - window.scrollY : 0);

    // Scrolls `box` to `top`, or as near as it can, with room under its end
    // for it to get to `least`, which clears the field of the keyboard. On a
    // page shorter than its box the first of that room only fills the box, so
    // it is measured again until the box can scroll that far.
    const scrollBox = (box, top, least = top) => {
        for (let tries = 0; tries < 8; tries++) {
            const short = least - (box.scrollHeight - box.clientHeight);
            if (short <= 0) break;
            roomy = box;
            box.style.paddingBottom = `${(parseFloat(getComputedStyle(box).paddingBottom) || 0) + short}px`;
        }
        dragged = false;
        box.scrollTo({ top, behavior: "smooth" });
    };

    // The box a field scrolls in: its nearest ancestor inside `root` that
    // scrolls, else null. With `still`, when none does it is the outermost one
    // whose content fits: given room, it scrolls too.
    const scrollerIn = (field, root, still) => {
        let fits = null;
        for (let el = field.parentElement; el && root.contains(el) && el !== root; el = el.parentElement) {
            const y = getComputedStyle(el).overflowY;
            if (y !== "auto" && y !== "scroll") continue;
            if (el.scrollHeight > el.clientHeight) return el;
            fits = el;
        }
        return still ? fits : null;
    };

    // Scrolls a box of lines to its cursor, which only a copy of its text can
    // place: the browser does it as the reader types, not as the box shrinks.
    const showCursor = (area) => {
        const { font, fontSize, letterSpacing, padding } = getComputedStyle(area);
        const copy = document.body.appendChild(document.createElement("div"));
        copy.style.cssText = `position: absolute; top: 0; visibility: hidden; box-sizing: border-box; width: ${area.clientWidth}px; white-space: pre-wrap; overflow-wrap: break-word; font: ${font}; letter-spacing: ${letterSpacing}; padding: ${padding}; padding-bottom: 0;`;
        copy.textContent = `${area.value.slice(0, area.selectionEnd)}|`;
        const bottom = copy.offsetHeight;
        const line = 2 * parseFloat(fontSize);
        copy.remove();
        area.scrollTop = Math.max(Math.min(area.scrollTop, bottom - 2 * line), bottom + line - area.clientHeight);
    };

    // Holds a box of lines to its own height or `room`, the smaller, so room
    // under its scroller's end can't shrink it either. At once, with no ease,
    // since it is measured right after.
    const fit = (area, room) => {
        if (!fitted) fitted = { area, height: area.offsetHeight };
        const height = `${Math.min(fitted.height, room)}px`;
        if (area.style.maxHeight === height) return;
        Object.assign(area.style, { minHeight: height, maxHeight: height, transition: "none" });
        showCursor(area);
    };

    // The bottom of a field and of the red line right under it, so a box marked
    // bad comes into view with what is wrong with it. A field that names the
    // button it goes with in `data-keep-with` brings that along too.
    const endOf = (field, { bottom }) => {
        const partner = document.getElementById(field.dataset.keepWith || "");
        if (partner) return Math.max(bottom, partner.getBoundingClientRect().bottom);
        if (!field.matches("input.input-error")) return bottom;
        const lines = (field.closest(".bottom-sheet") || document).querySelectorAll(".message-error");
        const near = [...lines]
            .map((line) => line.getBoundingClientRect())
            .find((line) => line.height && line.top >= bottom && line.top < bottom + 24);
        return near ? near.bottom : bottom;
    };

    // Lifts a screen that never scrolls (a card swipe's) by as much as clears the
    // field of the keyboard, short of putting it under the header, and says
    // whether the field is on one. The screen's layout holds still.
    const lift = (field) => {
        const screen = field.closest(".screen-content");
        if (!screen || getComputedStyle(screen).overflowY !== "hidden") return false;
        const moved = parseFloat(getComputedStyle(screen).translate.split(" ")[1]) || 0;
        const rect = field.getBoundingClientRect();
        const under = endOf(field, rect) - moved - shownTop() - height() + 8;
        const room = rect.top - moved - shownTop() - HEADER_PX - 8;
        ease(screen, Math.max(0, Math.min(under, room)));
        lifted = screen;
        return true;
    };

    // Moves a screen to `by` above its place, at once under reduced motion.
    const ease = (screen, by) => {
        const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
        screen.style.transition = still ? "none" : "translate 240ms cubic-bezier(.2, .8, .3, 1)";
        screen.style.translate = `0 ${-by}px`;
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
        if (!sheet && held && held.placed) return;
        const top = shownTop();
        const box = scrollerIn(field, sheet || document.documentElement, sheet && up);
        if (!box) {
            if (sheet || (up && lift(field))) return;
            const rect = field.getBoundingClientRect();
            if (rect.top < top + HEADER_PX || rect.bottom > top + height() - 8) {
                field.scrollIntoView({ block: "center", behavior: "smooth" });
            }
            return;
        }
        const shown = box.getBoundingClientRect();
        const from = Math.max(shown.top, top + (sheet ? 0 : HEADER_PX));
        const to = Math.min(shown.bottom, top + height() - 8);
        if (up && field.matches("textarea")) fit(field, to - from - 16);
        const rect = field.getBoundingClientRect();
        const end = endOf(field, rect);
        // In a screen the content moves only as far as clears the field of the
        // keyboard, so the rest of the screen keeps its place; its matches
        // open above it when there is more room there. Just after the focus
        // that is measured from the scroll before it, so the browser's own
        // jump to the field (iOS centers it, header and all) is taken back.
        if (!sheet && held && held.area === box && performance.now() - held.at < SETTLE_MS) {
            const shift = box.scrollTop - held.top;
            const bottom = end + shift;
            const want = held.top + Math.max(0, bottom - to + 8);
            if (Math.abs(box.scrollTop - want) > 1) scrollBox(box, want);
            return;
        }
        if (rect.top >= from + 8 && end <= to) return;
        const clear = box.scrollTop + end - to + 8;
        if (!sheet && rect.top >= from + 8) {
            scrollBox(box, clear);
            return;
        }
        scrollBox(box, box.scrollTop + rect.top - from - 16, clear);
    };

    // Once no finger is down and it has stopped, a window the reader moved under
    // the keyboard goes back, and the field's box scrolls that far instead, with
    // room for its end to clear the keyboard and no more.
    const settleWindow = (event) => {
        if (event.touches) touching = event.touches.length > 0;
        clearTimeout(settling);
        settling = setTimeout(() => {
            const field = focusedField();
            const moved = window.scrollY;
            if (touching || !field || !wasUp || !moved) return;
            const box = scrollerIn(field, field.closest(".bottom-sheet") || document.documentElement, true);
            window.scrollTo(0, 0);
            if (!box) return;
            const top = box.scrollTop + moved;
            box.style.paddingBottom = "";
            const covered = Math.max(0, box.getBoundingClientRect().bottom - height());
            box.style.paddingBottom = `${(parseFloat(getComputedStyle(box).paddingBottom) || 0) + covered}px`;
            roomy = box;
            box.scrollTop = top;
        }, 120);
    };

    // Leaves a screen at `top` with its header `pushed` up. The header's script
    // knows only scrolls, so it hears one up that shows the header whole, then
    // one down by `pushed`, with room for both, before anything is drawn.
    const placeHeader = (area, top, header, pushed) => {
        const shown = Math.max(0, top - pushed);
        scrollBox(area, area.scrollTop, shown + header.offsetHeight);
        for (const at of [shown + header.offsetHeight, shown, top]) {
            area.scrollTop = at;
            area.dispatchEvent(new Event("scroll"));
        }
        area.style.paddingBottom = "";
        roomy = null;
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
        if (fitted && fitted.area !== field) {
            Object.assign(fitted.area.style, { minHeight: "", maxHeight: "", transition: "" });
            fitted = null;
        }
        if (lifted && !up) {
            const screen = lifted;
            lifted = null;
            ease(screen, 0);
            // A screen with a `translate`, even of nothing, holds its fixed parts to itself.
            setTimeout(() => {
                if (screen !== lifted) Object.assign(screen.style, { transition: "", translate: "" });
            }, 260);
        }
        if (up) reveal();
        if (!field && roomy) {
            const box = roomy;
            roomy.style.paddingBottom = "";
            roomy = null;
            // The header's script takes a scroll from past the box's new end for
            // a bounce, so it hears once more where the box came to rest.
            requestAnimationFrame(() => box.dispatchEvent(new Event("scroll")));
        }
        if (!field && held) {
            const { area, top, placed, header, pushed } = held;
            held = null;
            if (placed) return;
            if (area.isConnected && area.scrollTop !== top) area.scrollTo({ top });
            if (area.isConnected && header) placeHeader(area, top, header, pushed);
        }
    };

    (viewport || window).addEventListener("resize", update);
    document.addEventListener("touchstart", () => { focusedAt = 0; }, { capture: true, passive: true });
    for (const type of ["touchstart", "touchend", "touchcancel", "scroll"]) {
        window.addEventListener(type, settleWindow, { capture: true, passive: true });
    }
    document.addEventListener("touchmove", () => { dragged = true; }, { capture: true, passive: true });
    document.addEventListener("scroll", (event) => {
        if (dragged && held && event.target === held.area) held.placed = true;
    }, { capture: true, passive: true });
    window.addEventListener("scroll", () => {
        if (window.scrollY && performance.now() - focusedAt < 2 * SETTLE_MS) update();
    }, { passive: true });
    document.addEventListener("focusin", () => {
        const field = focusedField();
        focusedAt = performance.now();
        if (field) dragged = false;
        if (field && held && held.placed) held = null;
        const area = field && !held ? field.closest(".screen-content") : null;
        if (area) held = { area, top: area.scrollTop, at: performance.now() };
        const header = area && area.parentElement.querySelector(":scope > .header-hides");
        if (header) Object.assign(held, { header, pushed: Math.abs(parseFloat(header.style.transform.slice(11))) || 0 });
        // A pressed row takes focus before its click, so leaving a field waits
        // for `focusout`: a list that moved in between would lose the click.
        if (field) update();
        // After the keyboard has come up and the page has settled.
        setTimeout(() => {
            update();
            reveal();
        }, 300);
    });
    document.addEventListener("focusout", () => setTimeout(update, 100));
})();
