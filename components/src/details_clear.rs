//! The card on a swipe screen slides clear of its docked details panel.
//!
//! On a wide window the card's details dock at the right as a fixed panel. When the shown panel
//! would lie over the card and the room left of the card fits it clear, the card slides left just
//! far enough to clear the panel, on the panel's own easing; with too little room it stays where
//! it is and the panel lies over it, and a panel that misses the card moves nothing. The room
//! left of the card ends at the stats column where one stands at the left. Hidden, the card
//! slides back. A loading pile's ghost card slides as the card that lands in its place. The
//! surfaces are the web's: Add, Remove, Commander swipe and the Oracle tag examples.

use dioxus::prelude::*;

/// Each surface: its body, its docked panel and its card stack, as selectors. The stack slides;
/// its top card's image is what clears the panel.
const SURFACES: [(&str, &str, &str); 3] = [
    (".web-cards-swipe", ".web-swipe-details", ".web-swipe-stack"),
    (
        ".web-swipe-select-body",
        ".web-swipe-select-details",
        ".web-swipe-stack",
    ),
    (
        ".web-examples-body",
        ".web-examples-details",
        ".web-swipe-stack",
    ),
];

/// The gap the card keeps from the panel, and from its body's left edge, in
/// CSS pixels.
const CLEAR_GAP_PX: u8 = 16;

/// Installs the slide once per tab: it measures each surface on a resize and
/// whenever a class changes (the panel shown or hidden, a card coming in or landing).
/// The card's own `translate` carries the shift, so its other transforms are
/// untouched; the panel's and the card's positions are read at rest, less any
/// slide in flight.
const DETAILS_CLEAR_JS: &str = r"
if (!window.__zwipeDetailsClear) {
    window.__zwipeDetailsClear = true;
    const surfaces = __SURFACES__;
    const gap = __GAP__;
    const offsetX = (el, prop) => {
        const v = getComputedStyle(el)[prop];
        if (!v || v === 'none') return 0;
        if (prop === 'transform') return new DOMMatrix(v).m41;
        return parseFloat(v) || 0;
    };
    const run = () => {
        for (const [bodySel, panelSel, cardSel] of surfaces) {
            for (const body of document.querySelectorAll(bodySel)) {
                const card = body.querySelector(cardSel);
                if (!card) continue;
                // A card coming back from an undo is a window's width to one side until it
                // lands; the slide holds until then, and the class change as it lands runs this
                // again with the card at rest.
                if (card.querySelector(`.swipe-stack-card.top[class*='card-stack-enter-']`)) continue;
                // A Dynamic card carried, or springing home from a throw it doesn't take, stands
                // off its rest by the drag; the slide holds until it is back, and the class change
                // as its spring ends runs this again with the card at rest.
                const carried = card.querySelector('.dynamic-swipe > .swipe-stack-card.top');
                if (card.matches('.dyn-spring') || card.querySelector('.dyn-spring')
                    || (carried && offsetX(carried, 'translate') !== 0)) continue;
                // A pile on its way shows a ghost card in the top card's box; measured by its
                // image, the ghost slides as far as the card that lands there.
                const top = card.querySelector('.swipe-stack-card.top img')
                    || card.querySelector('.swipe-stack-ghost-card img')
                    || card.querySelector('.swipe-stack-card.top')
                    || card;
                const panel = body.querySelector(panelSel);
                let shift = 0;
                const shown = panel && !body.classList.contains('web-details-hidden')
                    && getComputedStyle(panel).position === 'fixed';
                if (shown) {
                    const c = top.getBoundingClientRect();
                    const at = offsetX(card, 'translate');
                    const left = c.left - at;
                    const right = c.right - at;
                    const panelLeft = panel.getBoundingClientRect().left - offsetX(panel, 'transform');
                    const need = right - (panelLeft - gap);
                    const stats = body.querySelector('.web-swipe-stats');
                    const floor = stats && getComputedStyle(stats).position === 'fixed'
                        ? stats.getBoundingClientRect().right
                        : body.getBoundingClientRect().left;
                    const room = left - (floor + gap);
                    if (need > 0 && room >= need) shift = -need;
                }
                const next = shift ? `${shift}px 0` : '';
                if (card.style.translate !== next) card.style.translate = next;
            }
        }
    };
    let queued = false;
    const schedule = () => {
        if (queued) return;
        queued = true;
        requestAnimationFrame(() => { queued = false; run(); });
    };
    window.addEventListener('resize', schedule);
    new MutationObserver(schedule).observe(document.body, {
        subtree: true,
        childList: true,
        attributes: true,
        attributeFilter: ['class'],
    });
    schedule();
}
";

/// The slide's script with its surfaces and gap filled in.
fn script() -> String {
    let surfaces = SURFACES
        .iter()
        .map(|(body, panel, card)| format!("['{body}', '{panel}', '{card}']"))
        .collect::<Vec<_>>()
        .join(", ");
    DETAILS_CLEAR_JS
        .replace("__SURFACES__", &format!("[{surfaces}]"))
        .replace("__GAP__", &CLEAR_GAP_PX.to_string())
}

/// Installs the slide. Call once, in the root of a host that draws the swipe surfaces.
pub fn use_details_clear() {
    use_hook(|| {
        document::eval(&script());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_swipe_surface_and_the_examples_slide() {
        let js = script();
        for (body, panel, card) in SURFACES {
            assert!(
                js.contains(&format!("['{body}', '{panel}', '{card}']")),
                "{js}"
            );
        }
        assert!(js.contains(".web-examples-body"), "the examples slide too");
        assert!(
            js.contains(
                "['.web-swipe-select-body', '.web-swipe-select-details', '.web-swipe-stack']"
            ),
            "Commander swipe's panel is its own details, which it draws as web-swipe-select-details: {js}"
        );
    }

    #[test]
    fn a_card_coming_back_from_an_undo_is_measured_once_it_lands() {
        // Mid-entrance the top card sits a window's width to one side; measured there, it would
        // slide the whole stack off the screen.
        let skip = "if (card.querySelector(`.swipe-stack-card.top[class*='card-stack-enter-']`)) continue;";
        assert!(DETAILS_CLEAR_JS.contains(skip), "{DETAILS_CLEAR_JS}");
    }

    #[test]
    fn a_dynamic_card_off_its_rest_is_measured_once_it_is_back() {
        // A hard throw the stack doesn't take springs the card home from far to one side;
        // measured there, it would slide the whole stack the drag's width the other way.
        let hold = "if (card.matches('.dyn-spring') || card.querySelector('.dyn-spring')\n                    || (carried && offsetX(carried, 'translate') !== 0)) continue;";
        assert!(DETAILS_CLEAR_JS.contains(hold), "{DETAILS_CLEAR_JS}");
        assert!(DETAILS_CLEAR_JS.contains(
            "const carried = card.querySelector('.dynamic-swipe > .swipe-stack-card.top');"
        ));
    }

    #[test]
    fn a_ghost_card_is_measured_by_its_image_as_the_top_card_is() {
        // The whole stack is wider than its card's image, so measured by its box the ghost would
        // slide further than the card that lands in its place.
        let top = DETAILS_CLEAR_JS.find("'.swipe-stack-card.top img'");
        let ghost = DETAILS_CLEAR_JS.find("'.swipe-stack-ghost-card img'");
        let stack = DETAILS_CLEAR_JS.find("|| card;");
        assert!(
            matches!((top, ghost, stack), (Some(t), Some(g), Some(s)) if t < g && g < s),
            "{DETAILS_CLEAR_JS}"
        );
    }

    #[test]
    fn the_card_moves_only_when_it_overlaps_and_the_room_fits_it() {
        assert!(
            DETAILS_CLEAR_JS.contains("if (need > 0 && room >= need) shift = -need;"),
            "{DETAILS_CLEAR_JS}"
        );
    }
}
