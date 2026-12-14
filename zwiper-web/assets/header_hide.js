// The header follows the scroll while it is folded, as the app's does: scrolling
// a screen down slides the header up, point for point, until it is gone, and
// any scroll up slides it back the same way. At the top of the screen it is
// always fully shown. The web's copy of zwiper's header_hide.js, keyed to the
// shell: the header is `.web-shell > .web-app-nav` and the scroller is the
// shell's `.web-scroll-screen`. Where the full bar fits (from 1240px, the
// fold's edge in media.rs) the header sits in the flow and holds still. One listener, in the capture phase since scroll events do
// not bubble, serves every screen. It guards itself so a second load does
// nothing.
(() => {
    if (window.__zwipeWebHeaderHide) return;
    window.__zwipeWebHeaderHide = true;

    const phone = window.matchMedia("(max-width: 1239px)");

    // The last scroll position seen per scroll area, and how far each header is
    // pushed up, in pixels.
    const lastTop = new WeakMap();
    const offset = new WeakMap();

    const headerOf = (area) => {
        const shell = area.closest(".web-shell");
        return shell && shell.querySelector(":scope > .web-app-nav");
    };

    document.addEventListener(
        "scroll",
        (event) => {
            if (!phone.matches) return;
            const area = event.target;
            if (!(area instanceof Element) || !area.classList.contains("web-scroll-screen")) return;
            const nav = headerOf(area);
            if (!nav) return;
            // The menu drawer or the theme sheet is open: leave the header where it is.
            if (nav.querySelector(".bottom-sheet.show")) return;

            const top = Math.max(0, area.scrollTop);
            const bottom = area.scrollHeight - area.clientHeight;
            const previous = lastTop.has(area) ? lastTop.get(area) : top;
            lastTop.set(area, top);
            // The bounce past the bottom edge, and its spring back, are not
            // scrolling: at the bottom the header may only go, never come back.
            if (top > bottom || previous > bottom) return;
            if (top < previous && top >= bottom - 2) return;

            const height = nav.offsetHeight;
            let pushed = (offset.get(nav) || 0) + (top - previous);
            pushed = top <= 0 ? 0 : Math.min(height, Math.max(0, pushed));
            offset.set(nav, pushed);
            nav.style.transform = pushed ? `translateY(${-pushed}px)` : "";
            // A transform makes the header the containing block of the closed theme drawer inside
            // it, whose layout would spill past the window and give the page a scrollbar; while the
            // header is pushed up nothing of it opens, so it clips.
            nav.style.overflow = pushed ? "clip" : "";
        },
        { capture: true, passive: true },
    );

    // A header whose screen sits at the top is fully shown. The shell keeps
    // its header across screens, so one that slid away on a scrolled screen
    // would otherwise arrive on the next screen already gone. The screen is
    // the innermost scroll area: a layer over the page (a deck's Cards)
    // scrolls on its own, from its top.
    const reset = () => {
        for (const nav of document.querySelectorAll(".web-shell > .web-app-nav")) {
            const areas = nav.parentElement.querySelectorAll(".web-scroll-screen");
            const area = areas.item(areas.length - 1);
            if (phone.matches && area && area.scrollTop > 0) continue;
            if (area) lastTop.delete(area);
            offset.delete(nav);
            nav.style.transform = "";
            nav.style.overflow = "";
        }
    };
    new MutationObserver(reset).observe(document.documentElement, { childList: true, subtree: true });

    // A header control taking focus (Tab back up to Back or the menu) brings the header back in
    // full, so the focus never sits above the window; the next scroll down slides it away again.
    document.addEventListener("focusin", (event) => {
        const nav = event.target instanceof Element && event.target.closest(".web-shell > .web-app-nav");
        if (!nav || !offset.get(nav)) return;
        offset.set(nav, 0);
        nav.style.transform = "";
        nav.style.overflow = "";
    });
    // A window widened past the fold shows the header in the flow again.
    phone.addEventListener("change", reset);
})();
