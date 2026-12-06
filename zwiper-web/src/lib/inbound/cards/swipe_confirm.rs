//! What a swipe screen says after a swipe, as the user's swipe
//! confirmations setting has it: `Last` and the last action's short word in
//! chips at the screen's top, a toast with that word for each, or nothing.
//! The short words keep stacked toasts close in width.

use std::time::Duration;

use components::{TOAST_QUICK, use_kept};
use dioxus::prelude::*;
use dioxus_primitives::toast::{ToastOptions, Toasts, use_toast};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::user::settings::SwipeConfirmations;
use zwipe_ui::confirm::{LAST, WORD_WIDTH, chip_word};
use zwipe_ui::hint::Role;
use zwipe_ui::screens::add_cards;

/// What a confirmation says of its swipe, which sets its toast's color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// A neutral action: skipped, kept, moved, undone.
    Info,
    /// An action that changed the deck: added, removed, picked.
    Success,
}

/// A swipe screen's confirmations. `Copy`; from [`use_swipe_confirm`].
#[derive(Clone, Copy)]
pub struct SwipeConfirm {
    session: Signal<Option<Session>>,
    toast: Toasts,
    /// The chip's words, with a count that changes on every confirmation so
    /// the same words said twice ease in again.
    said: Signal<Option<(u32, String)>>,
}

impl std::fmt::Debug for SwipeConfirm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SwipeConfirm")
            .field("said", &*self.said.peek())
            .finish_non_exhaustive()
    }
}

impl PartialEq for SwipeConfirm {
    fn eq(&self, other: &Self) -> bool {
        self.said == other.said
    }
}

impl SwipeConfirm {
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

    /// Confirms a neutral action: skipped, kept, moved, undone.
    pub fn info(self, text: impl Into<String>) {
        self.say(Tone::Info, &text.into(), None, TOAST_QUICK);
    }

    /// Confirms an action that changed the deck: added, removed, picked.
    pub fn success(self, text: impl Into<String>) {
        self.say(Tone::Success, &text.into(), None, TOAST_QUICK);
    }

    /// [`Self::success`] with `chip` in the quiet chip in place of the text's
    /// own word.
    pub fn success_as(self, text: impl Into<String>, chip: &'static str) {
        self.say(Tone::Success, &text.into(), Some(chip), TOAST_QUICK);
    }

    /// [`Self::success`], its toast up for `lasting` rather than the quick
    /// band.
    pub fn success_for(self, text: impl Into<String>, lasting: Duration) {
        self.say(Tone::Success, &text.into(), None, lasting);
    }

    /// Updates the chip with `text` in chip mode, and raises no toast in any
    /// mode: for a swipe whose own toast gives way to another one.
    pub fn quietly(self, text: impl Into<String>) {
        self.quietly_as(&text.into(), None);
    }

    /// [`Self::quietly`], with `chip` in place of the text's own word when
    /// given.
    pub fn quietly_as(self, text: &str, chip: Option<&'static str>) {
        let shows_chip = self
            .session
            .peek()
            .as_ref()
            .is_some_and(|s| s.settings.swipe_confirmations == SwipeConfirmations::Chip);
        if shows_chip {
            self.set_chip(text, chip);
        }
    }

    /// Shows `chip`, or `text`'s chip word, easing in again even when it
    /// repeats.
    fn set_chip(self, text: &str, chip: Option<&'static str>) {
        let mut said = self.said;
        let count = said.peek().as_ref().map_or(0, |(n, _)| n.wrapping_add(1));
        let word = chip.unwrap_or_else(|| chip_word(text));
        said.set(Some((count, word.to_owned())));
    }

    fn say(self, tone: Tone, text: &str, chip: Option<&'static str>, lasting: Duration) {
        let setting = self
            .session
            .peek()
            .as_ref()
            .map_or_default(|s| s.settings.swipe_confirmations);
        match setting {
            SwipeConfirmations::Chip => self.set_chip(text, chip),
            SwipeConfirmations::Toasts => {
                let word = chip.unwrap_or_else(|| chip_word(text)).to_owned();
                let options = ToastOptions::default().duration(lasting);
                match tone {
                    Tone::Success => self.toast.success(word, options),
                    Tone::Info => self.toast.info(word, options),
                }
            }
            SwipeConfirmations::Off => {}
        }
    }
}

/// The screen's confirmations, starting with nothing said, kept under `slot`.
pub fn use_swipe_confirm(slot: &str) -> SwipeConfirm {
    SwipeConfirm {
        session: use_context(),
        toast: use_toast(),
        // Kept per screen, so Back from a page opened over it (a set chip, a card) finds the chips as they were.
        said: use_kept(&format!("{slot} said"), || None),
    }
}

/// The last confirmation: a `Last` label chip, as From labels the source
/// chip, then the action's word in the source chip's style. It takes no click
/// and shows nothing until a swipe says something, nor while `at_end`: the
/// pile has run out, and the end's toast replaces the last swipe's line, so
/// the chips would only repeat the swipe before it. Its place is held either
/// way, at the widest word's width.
#[component]
pub fn SwipeConfirmPair(confirm: SwipeConfirm, #[props(default)] at_end: bool) -> Element {
    rsx! {
        ConfirmWords { said: (confirm.said)(), at_end }
    }
}

/// [`SwipeConfirmPair`]'s chips for what the last swipe `said`.
#[component]
fn ConfirmWords(said: Option<(u32, String)>, at_end: bool) -> Element {
    rsx! {
        if let (false, Some((count, text))) = (at_end, said) {
            span { class: "swipe-confirm-pair",
                span { class: "stat-chip stat-chip-p1 chip-row-label", "{LAST}" }
                // A one-item list keyed by the count, so each confirmation mounts
                // a new word and its fade plays again.
                for (count, text) in [(count, text)] {
                    span {
                        key: "{count}",
                        class: "chip selected swipe-confirm-word",
                        style: "min-width: {WORD_WIDTH}ch; box-sizing: content-box; text-align: center;",
                        "{text}"
                    }
                }
            }
        } else {
            // Nothing to say yet: the pair holds its place unseen, so the first word lands
            // without moving the row.
            span { class: "swipe-confirm-pair swipe-confirm-held", "aria-hidden": "true",
                span { class: "stat-chip stat-chip-p1 chip-row-label", "{LAST}" }
                span {
                    class: "chip selected swipe-confirm-word",
                    style: "min-width: {WORD_WIDTH}ch; box-sizing: content-box; text-align: center;",
                    "\u{a0}"
                }
            }
        }
    }
}

/// The swipe screen's top left: its title ([`SwipeTitle`]), then the
/// last confirmation ([`SwipeConfirmPair`]). Neither takes a click. From the
/// stats column's width up, a screen that mounts these in its card column
/// shows them as a line at that column's top. A screen with a From row
/// leaves `confirm` out and places the pair at that row's right end
/// instead; from the stats column's width up it puts the title at that
/// row's start too.
#[component]
pub fn SwipeScreenChips(
    #[props(into)] title: String,
    tone: Role,
    confirm: Option<SwipeConfirm>,
    #[props(default)] at_end: bool,
) -> Element {
    rsx! {
        div { class: "web-screen-chips",
            SwipeTitle { title, tone }
            if let Some(confirm) = confirm {
                SwipeConfirmPair { confirm, at_end }
            }
        }
    }
}

/// A swipe screen's From row, in flow above the card: the title when `titled` (beside the stats
/// column), then From and the source chips (`children`) as one group, then the last swipe's pair
/// at the row's right end. Where one line is too narrow the pair wraps under the chips.
#[component]
pub fn SwipeSourceRow(
    #[props(into)] title: String,
    tone: Role,
    titled: bool,
    confirm: SwipeConfirm,
    at_end: bool,
    children: Element,
) -> Element {
    rsx! {
        div { class: "swipe-source-row",
            if titled {
                SwipeTitle { title, tone }
            }
            span { class: "swipe-source-chips",
                span { class: "stat-chip stat-chip-p1 chip-row-label", "{add_cards::FROM}" }
                {children}
            }
            SwipeConfirmPair { confirm, at_end }
        }
    }
}

/// The swipe screen's title, shown on a wide window as text in `tone`, the
/// screen's own action color.
#[component]
pub fn SwipeTitle(#[props(into)] title: String, tone: Role) -> Element {
    let var = tone.css_var();
    let name = var.strip_prefix("--").unwrap_or(var);
    let paint = format!("--tone-ink: var(--ink-{name}, var({var}));");
    rsx! {
        span { class: "web-screen-title", style: "{paint}", "{title}" }
    }
}

#[cfg(test)]
mod tests {
    use dioxus::prelude::*;

    use super::ConfirmWords;

    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// The pair holds the widest word's place before the first swipe and with any word after
    /// it, so no word moves the From row's wrap or the card under it.
    #[test]
    fn the_pair_holds_its_place_whatever_it_says() {
        let held = render(|| rsx! { ConfirmWords { said: None, at_end: false } });
        let short =
            render(|| rsx! { ConfirmWords { said: Some((0, "Kept".to_owned())), at_end: false } });
        let long = render(
            || rsx! { ConfirmWords { said: Some((1, "Removed".to_owned())), at_end: false } },
        );
        let ended =
            render(|| rsx! { ConfirmWords { said: Some((2, "Kept".to_owned())), at_end: true } });
        assert!(held.contains("swipe-confirm-held"), "{held}");
        assert!(ended.contains("swipe-confirm-held"), "{ended}");
        for html in [&held, &short, &long, &ended] {
            assert!(
                html.contains("min-width: 7ch; box-sizing: content-box;"),
                "{html}"
            );
        }
        assert!(
            short.contains(">Kept<") && !short.contains("swipe-confirm-held"),
            "{short}"
        );
    }
}
