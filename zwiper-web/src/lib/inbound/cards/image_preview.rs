//! The app's lifted card, opened by a row's or a panel's `Image`.

use std::collections::HashMap;
use std::time::Duration;

use components::{
    CARD_LIFT_MS, CardLift, keys, share_face, use_card_lift, use_lift_reopen, use_overlay_back,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_ui::card::finish::Finish;

use crate::outbound::timer;

/// Focuses the open lift's wrapper, for its keys, without scrolling the page. A card the keyboard
/// held (focus drawn as a keyboard's) is remembered as `window.__zwipeLiftFrom`, so setting the lift
/// down gives focus back to it; a lift opened while another sets down keeps the first's card. A hand
/// card a press focused (`data-pressed`) is not remembered, though the browser may draw its focus
/// as a keyboard's right after a key.
const FOCUS_JS: &str = "{ const at = document.activeElement; \
    if (at && at !== document.body && !at.closest('.web-card-lift')) window.__zwipeLiftFrom = at.matches(':focus-visible') && !at.closest('[data-pressed]') ? at : null; \
    document.querySelector('.web-card-lift')?.focus({ preventScroll: true }); }";

/// Where focus goes once the card is down: the first element `selector` matches, else the card the
/// keyboard held when the lift opened ([`FOCUS_JS`]) if it is still on the page and focus is still
/// on the lift or nowhere. Never scrolls the page.
fn refocus_js(selector: Option<&str>) -> String {
    let named = selector.map_or_else(
        || "null".to_owned(),
        |selector| format!("document.querySelector({selector:?})"),
    );
    format!(
        "{{ const from = window.__zwipeLiftFrom; window.__zwipeLiftFrom = null; \
         const to = {named} || (from && from.isConnected && (!document.activeElement || document.activeElement === document.body || document.activeElement.closest('.web-card-lift')) ? from : null); \
         to?.focus({{ preventScroll: true }}); }}"
    )
}

/// How long the set-down plays before the preview clears.
const DISMISS: Duration = Duration::from_millis(CARD_LIFT_MS);

/// The card in `card` lifted over everything ([`CardLift`]), opened on its
/// face (0 = front). A clear click beside it, Esc or I sets it down, and a
/// card opened while it does lifts once it has. A drag carries and turns it,
/// the flip control turns a double-faced card, and V turns it too (the lift answers V itself).
/// `above` and `below` stand over and under the card, as [`CardLift`] places them.
#[component]
pub fn ImagePreview(
    mut card: Signal<Option<(ScryfallData, usize)>>,
    /// Where focus goes once the card is down, for a lift opened from a sheet whose keys should
    /// work again at once. Left out, focus goes back to the card the keyboard held, else stays where
    /// the browser leaves it.
    #[props(default)]
    refocus: Option<&'static str>,
    /// The finish the card shines in, where the host knows it (a printing picked as a foil
    /// copy). Left out, the lift reads it from the page's copies or the printing.
    #[props(default)]
    finish: Option<Finish>,
    #[props(default)] above: Option<Element>,
    #[props(default)] below: Option<Element>,
    /// The screen's shared faces, which the lift's Flip turns, so every place the card shows on
    /// the screen turns with it.
    #[props(default)]
    faces: Option<Signal<HashMap<Uuid, usize>>>,
) -> Element {
    use_card_lift();
    let mut dismissing = use_signal(|| false);
    let reopen = use_lift_reopen(card, dismissing);
    let mut open = use_signal(|| false);
    let layer = use_overlay_back(open);
    // The back stack closes `open`; the card sets down after it.
    use_effect(move || {
        let shown = card().is_some();
        if shown != *open.peek() && !*dismissing.peek() {
            open.set(shown);
        }
    });
    let mut dismiss = move || {
        if *dismissing.peek() {
            return;
        }
        dismissing.set(true);
        spawn(async move {
            timer::sleep(DISMISS).await;
            reopen.end().await;
            document::eval(&refocus_js(refocus));
        });
    };
    use_effect(move || {
        if !open() && card.peek().is_some() {
            dismiss();
        }
    });
    rsx! {
        if let Some((sd, face)) = card() {
            div {
                class: "web-card-lift",
                tabindex: "-1",
                // Focus without a scroll: the wrapper sits wherever its row is, and a scroll would
                // carry the card the lift grows out of off screen.
                onmounted: move |_| {
                    document::eval(FOCUS_JS);
                },
                onkeydown: move |event: KeyboardEvent| {
                    if event.key() == Key::Tab {
                        event.prevent_default();
                        document::eval(&keys::tab_round_js(".web-card-lift", event.modifiers().shift()));
                    }
                },
                CardLift {
                    key: "{sd.id}",
                    on_face_change: share_face(faces, sd.id),
                    sd,
                    face,
                    finish,
                    above,
                    below,
                    closing: dismissing(),
                    style: layer().map(|z| format!("--overlay-z: {z};")),
                    on_close: move |()| open.set(false),
                }
            }
        }
    }
}
