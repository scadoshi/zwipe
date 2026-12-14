//! A card lifted up close over the page, as the web app's Image opens it, for the Sets pages'
//! `i` and their details' Image button.

use components::keys;
use components::{CARD_LIFT_MS, CardLift, use_card_lift, use_lift_reopen, use_overlay_back};
use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::ScryfallData;

use crate::components::sleep_ms;

/// Focuses the open lift's wrapper, for its keys, without scrolling the page.
const FOCUS_JS: &str =
    "document.querySelector('.zite-card-lift')?.focus({ preventScroll: true });";

/// The card in `card` lifted over everything ([`CardLift`]), opened on its face (0 = front). A
/// clear click beside it, Esc or `i` sets it down, and a card opened while it does lifts once it
/// has. A drag carries and turns it, and its flip control or `v` turns a double-faced card.
#[component]
pub(crate) fn ImagePreview(mut card: Signal<Option<(ScryfallData, usize)>>) -> Element {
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
            sleep_ms(u32::try_from(CARD_LIFT_MS).unwrap_or(u32::MAX)).await;
            reopen.end().await;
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
                class: "zite-card-lift",
                tabindex: "-1",
                onmounted: move |_| {
                    document::eval(FOCUS_JS);
                },
                onkeydown: move |event: KeyboardEvent| {
                    if event.key() == Key::Tab {
                        event.prevent_default();
                        document::eval(&keys::tab_round_js(".zite-card-lift", event.modifiers().shift()));
                    }
                },
                CardLift {
                    key: "{sd.id}",
                    sd,
                    face,
                    closing: dismissing(),
                    style: layer().map(|z| format!("--overlay-z: {z};")),
                    on_close: move |()| open.set(false),
                }
            }
        }
    }
}
