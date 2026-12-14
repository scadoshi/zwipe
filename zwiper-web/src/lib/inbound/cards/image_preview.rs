//! The app's lifted card, opened by a row's or a panel's `Image`.

use std::time::Duration;

use components::keys;
use components::{CARD_LIFT_MS, CardLift, use_card_lift, use_lift_reopen, use_overlay_back};
use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_ui::card::finish::Finish;

use crate::outbound::timer;

/// Focuses the open lift's wrapper, for its keys, without scrolling the page.
const FOCUS_JS: &str = "document.querySelector('.web-card-lift')?.focus({ preventScroll: true });";

/// Focuses the first element `selector` matches, without scrolling the page.
fn refocus_js(selector: &str) -> String {
    format!("document.querySelector({selector:?})?.focus({{ preventScroll: true }});")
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
    /// work again at once. Left out, focus stays where the browser leaves it.
    #[props(default)]
    refocus: Option<&'static str>,
    /// The finish the card shines in, where the host knows it (a printing picked as a foil
    /// copy). Left out, the lift reads it from the page's copies or the printing.
    #[props(default)]
    finish: Option<Finish>,
    #[props(default)] above: Option<Element>,
    #[props(default)] below: Option<Element>,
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
            if let Some(selector) = refocus {
                document::eval(&refocus_js(selector));
            }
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
