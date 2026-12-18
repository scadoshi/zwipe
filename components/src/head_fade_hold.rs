//! Holding a deck page's rows until its head has faded in.
//!
//! The head fades in over its ghosts for [`HEAD_FADE_MS`] when the deck lands. Mounting the card
//! rows in the same moments stalls painting on a phone and the fade never shows, so the rows wait
//! for it and the ghosts hold their places meanwhile.

use dioxus::prelude::*;

use crate::sleep::sleep_ms;

/// How long the head's fade takes, in milliseconds; `deck-swap-in` in the stylesheet takes 0.3s.
pub const HEAD_FADE_MS: u32 = 300;

/// Whether the deck's rows may show: `loaded` (the deck is in) and the head's fade over its
/// ghosts has run, counted from when `head_in` (the head has its facts) first turns true. A page
/// that opens with the head already in has no fade to wait for.
pub fn use_after_head_fade(head_in: ReadSignal<bool>, loaded: ReadSignal<bool>) -> bool {
    let mut faded = use_signal(|| *head_in.peek());
    let mut waiting = use_signal(|| false);
    use_effect(move || {
        if head_in() && !*faded.peek() && !*waiting.peek() {
            waiting.set(true);
            spawn(async move {
                sleep_ms(HEAD_FADE_MS).await;
                faded.set(true);
            });
        }
    });
    loaded() && faded()
}
