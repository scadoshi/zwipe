//! What a swipe screen says after a swipe, as the user's swipe
//! confirmations setting has it: `Last` and the last action's short word in
//! chips at the screen's top, a toast with that word for each, or nothing.
//! The short words keep stacked toasts close in width.

use components::Toasts;
use dioxus::prelude::*;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::user::settings::SwipeConfirmations;
use zwipe_ui::confirm::LAST;
use zwipe_ui::toast::Toast;

use crate::inbound::components::ui_toast;

/// The chip's words, with a count that changes on every confirmation so the
/// same words said twice ease in again.
pub(crate) type Said = Signal<Option<(u32, String)>>;

/// Confirms a swipe's `toast` as the session's setting says: its short word
/// in the screen's chip (`said`), a toast saying that word, or nothing.
pub(crate) fn confirm(
    session: Signal<Option<Session>>,
    toasts: Toasts,
    mut said: Said,
    toast: Toast,
) {
    let setting = session
        .peek()
        .as_ref()
        .map_or_default(|s| s.settings.swipe_confirmations);
    match setting {
        SwipeConfirmations::Chip => {
            let count = said.peek().as_ref().map_or(0, |(n, _)| n.wrapping_add(1));
            said.set(Some((count, toast.chip_word().to_owned())));
        }
        SwipeConfirmations::Toasts => {
            let word = toast.chip_word().to_owned();
            let mut short = toast;
            short.text = word;
            ui_toast::raise(toasts, short);
        }
        SwipeConfirmations::Off => {}
    }
}

/// The last confirmation at the swipe screen's top: a `Last` label chip, as
/// From labels the source chip, then the action's word in the source chip's
/// style. A screen with the From row places it at that row's right end; one
/// without, at its top left. It takes no click and draws nothing until a
/// swipe says something, nor while `at_end`: the pile has run out, and the
/// end's toast replaces the last swipe's line, so the chip would only repeat
/// the swipe before it.
#[component]
pub(crate) fn SwipeConfirmChip(said: Said, #[props(default)] at_end: bool) -> Element {
    rsx! {
        div { class: "swipe-confirm",
            if let (false, Some((count, text))) = (at_end, said()) {
                span { class: "swipe-confirm-pair",
                    span { class: "stat-chip stat-chip-p1 chip-row-label", "{LAST}" }
                    // A one-item list keyed by the count, so each confirmation mounts
                    // a new word and its fade plays again.
                    for (count, text) in [(count, text)] {
                        span { key: "{count}", class: "chip selected swipe-confirm-word", "{text}" }
                    }
                }
            }
        }
    }
}
