//! What a swipe screen says after a swipe: `Last` and the last action's short word in chips at
//! the screen's top.

use dioxus::prelude::*;
use zwipe_ui::toast::Toast;

/// The chip's words, with a count that changes on every confirmation so the
/// same words said twice ease in again.
pub(crate) type Said = Signal<Option<(u32, String)>>;

/// Shows a swipe's `toast` as its short word in the screen's chip (`said`), easing in again even
/// when it repeats.
pub(crate) fn confirm(mut said: Said, toast: &Toast) {
    let count = said.peek().as_ref().map_or(0, |(n, _)| n.wrapping_add(1));
    said.set(Some((count, toast.chip_word().to_owned())));
}

/// The last confirmation at the swipe screen's top, [`components::ConfirmWords`]. A screen with
/// the From row places it at that row's right end; one without takes the same row with only the
/// words ([`components::LastRow`]), so its card starts where a From row's screen's does.
#[component]
pub(crate) fn SwipeConfirmChip(said: Said, #[props(default)] at_end: bool) -> Element {
    rsx! {
        components::LastRow { said: said(), at_end }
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
