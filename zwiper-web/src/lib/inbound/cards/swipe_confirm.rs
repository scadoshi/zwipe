//! What a swipe screen says after a swipe: `Last` and the last action's short word in chips at
//! the screen's top.

use components::use_kept;
use dioxus::prelude::*;
use zwipe_ui::confirm::chip_word;

/// A swipe screen's confirmations. `Copy`; from [`use_swipe_confirm`].
#[derive(Clone, Copy)]
pub struct SwipeConfirm {
    /// The chip's words, with a count that changes on every confirmation so
    /// the same words said twice ease in again.
    said: Signal<Option<(u32, String)>>,
}

impl std::fmt::Debug for SwipeConfirm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SwipeConfirm")
            .field("said", &*self.said.peek())
            .finish()
    }
}

impl PartialEq for SwipeConfirm {
    fn eq(&self, other: &Self) -> bool {
        self.said == other.said
    }
}

impl SwipeConfirm {
    /// The chip's words and their count, as [`components::FromRow`] and [`SwipeConfirmPair`]
    /// draw them.
    pub fn said(self) -> Option<(u32, String)> {
        (self.said)()
    }

    /// The word the chip shows, if any, for a screen to keep as it goes.
    pub fn last(self) -> Option<String> {
        self.said
            .try_peek()
            .ok()
            .and_then(|said| said.as_ref().map(|(_, word)| word.clone()))
    }

    /// Shows `word` in the chip again on the way back to a screen, unless it already shows one.
    pub fn say_again(self, word: String) {
        let mut said = self.said;
        if said.peek().is_none() {
            said.set(Some((0, word)));
        }
    }

    /// Shows `text`'s chip word in the chip.
    pub fn say(self, text: &str) {
        self.say_as(text, None);
    }

    /// Shows `chip`, or `text`'s chip word when `chip` is `None`, easing in again even when it
    /// repeats.
    pub fn say_as(self, text: &str, chip: Option<&'static str>) {
        let mut said = self.said;
        let count = said.peek().as_ref().map_or(0, |(n, _)| n.wrapping_add(1));
        let word = chip.unwrap_or_else(|| chip_word(text));
        said.set(Some((count, word.to_owned())));
    }
}

/// The screen's confirmations, starting with nothing said, kept under `slot`.
pub fn use_swipe_confirm(slot: &str) -> SwipeConfirm {
    SwipeConfirm {
        // Kept per screen, so Back from a page opened over it (a set chip, a card) finds the chips as they were.
        said: use_kept(&format!("{slot} said"), || None),
    }
}

/// The last confirmation, [`components::ConfirmWords`], for this screen's confirmations.
#[component]
pub fn SwipeConfirmPair(confirm: SwipeConfirm, #[props(default)] at_end: bool) -> Element {
    rsx! {
        components::ConfirmWords { said: confirm.said(), at_end }
    }
}

/// The last confirmation ([`SwipeConfirmPair`]) at the swipe screen's top left, for a screen with no From row. It takes no click.
#[component]
pub fn SwipeScreenChips(confirm: SwipeConfirm, #[props(default)] at_end: bool) -> Element {
    rsx! {
        div { class: "web-screen-chips",
            SwipeConfirmPair { confirm, at_end }
        }
    }
}
