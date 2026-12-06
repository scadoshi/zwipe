//! What a swipe screen says after a swipe, as the user's swipe
//! confirmations setting has it: `Last` and the last action's short word in
//! chips at the screen's top, a toast with that word for each, or nothing.
//! The short words keep stacked toasts close in width.

use components::Toasts;
use dioxus::prelude::*;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::user::settings::SwipeConfirmations;
use zwipe_ui::toast::Toast;

use crate::inbound::components::ui_toast;

/// The chip's words, with a count that changes on every confirmation so the
/// same words said twice ease in again.
pub(crate) type Said = Signal<Option<(u32, String)>>;

/// Confirms a swipe's `toast` as the session's setting says: its short word
/// in the screen's chip (`said`), a toast saying that word, or nothing.
pub(crate) fn confirm(session: Signal<Option<Session>>, toasts: Toasts, said: Said, toast: Toast) {
    let setting = session
        .peek()
        .as_ref()
        .map_or_default(|s| s.settings.swipe_confirmations);
    match setting {
        SwipeConfirmations::Chip => say(said, toast.chip_word()),
        SwipeConfirmations::Toasts => {
            let word = toast.chip_word().to_owned();
            let mut short = toast;
            short.text = word;
            ui_toast::raise(toasts, short);
        }
        SwipeConfirmations::Off => {}
    }
}

/// Puts a confirmation whose toast gave way to another in the screen's chip (`said`), when the
/// session's setting shows the chip; it raises no toast in any setting.
pub(crate) fn quietly(session: Signal<Option<Session>>, said: Said, toast: &Toast) {
    let chip = session
        .peek()
        .as_ref()
        .is_some_and(|s| s.settings.swipe_confirmations == SwipeConfirmations::Chip);
    if chip {
        say(said, toast.chip_word());
    }
}

/// Shows `word` in the chip, easing in again even when it repeats.
fn say(mut said: Said, word: &str) {
    let count = said.peek().as_ref().map_or(0, |(n, _)| n.wrapping_add(1));
    said.set(Some((count, word.to_owned())));
}

/// The last confirmation at the swipe screen's top, [`components::ConfirmWords`]. A screen with
/// the From row places it at that row's right end; one without, at its top left.
#[component]
pub(crate) fn SwipeConfirmChip(said: Said, #[props(default)] at_end: bool) -> Element {
    rsx! {
        div { class: "swipe-confirm",
            components::ConfirmWords { said: said(), at_end }
        }
    }
}

#[cfg(test)]
mod tests {
    use dioxus::prelude::*;

    use super::SwipeConfirmChip;

    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// The chip holds the widest word's place before the first swipe and with any word after
    /// it, so a word of another length never moves the From row's wrap or the card under it.
    #[test]
    fn the_chip_holds_its_place_whatever_it_says() {
        let held = render(|| {
            let said = use_signal(|| None);
            rsx! { SwipeConfirmChip { said } }
        });
        let long = render(|| {
            let said = use_signal(|| Some((0, "Removed".to_owned())));
            rsx! { SwipeConfirmChip { said } }
        });
        assert!(held.contains("swipe-confirm-held"), "{held}");
        assert!(
            !long.contains("swipe-confirm-held") && long.contains(">Removed<"),
            "{long}"
        );
        for html in [&held, &long] {
            assert!(
                html.contains("min-width: 7ch; box-sizing: content-box;"),
                "{html}"
            );
        }
    }
}
