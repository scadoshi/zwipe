//! The screen's title at the top of its content, on web and in the app.

use dioxus::prelude::*;

use crate::InfoButton;

/// The `?` of what is on view (an overlay screen's over the page's own),
/// provided by the app's shell, so a screen that draws its own `h1` (a
/// deck's head, the card search's results) puts the `?` right after it with
/// [`ScreenHintButton`].
#[derive(Clone, Copy, PartialEq)]
pub struct ScreenHint(pub ReadSignal<Option<Callback<()>>>);

impl std::fmt::Debug for ScreenHint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScreenHint").finish_non_exhaustive()
    }
}

/// Provides [`ScreenHint`] for a screen with no frame to give it, the app's:
/// its `?` sets `open`, the screen's hint dialog.
pub fn use_screen_hint(mut open: Signal<bool>) {
    let hint = use_signal(|| Some(Callback::new(move |()| open.set(true))));
    use_context_provider(|| ScreenHint(hint.into()));
}

/// The screen's `?` from its frame's [`ScreenHint`], or nothing where the
/// screen has no hint or no frame provides one.
#[component]
pub fn ScreenHintButton() -> Element {
    let open = try_use_context::<ScreenHint>().and_then(|ScreenHint(hint)| hint());
    rsx! {
        if let Some(open) = open {
            InfoButton { onclick: move |_| open.call(()) }
        }
    }
}

/// The screen's one `h1`, at the top of its content at every width, on the
/// content's own left edge, with the screen's `?` right after it when the
/// screen has a hint. A long title wraps; it is never cut off. The nav above
/// carries no title.
#[component]
pub fn ScreenTitle(title: String, #[props(default)] on_hint: Option<Callback<()>>) -> Element {
    rsx! {
        header { class: "screen-title",
            h1 { class: "screen-title-text", "{title}" }
            if let Some(open) = on_hint {
                InfoButton { onclick: move |_| open.call(()) }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Renders the Settings title, with a `?` when `hinted`.
    fn render(hinted: bool) -> String {
        let mut dom = VirtualDom::new_with_props(
            |hinted: bool| {
                let on_hint = hinted.then(|| Callback::new(|()| {}));
                rsx! { ScreenTitle { title: "Settings", on_hint } }
            },
            hinted,
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_title_is_the_screen_s_heading_and_its_question_mark_follows_it() {
        let html = render(true);
        let heading = html.find(r#"<h1 class="screen-title-text">Settings</h1>"#);
        let hint = html.find(r#"class="info-button""#);
        assert!(
            heading.zip(hint).is_some_and(|(h, q)| h < q),
            "the ? sits right after the title: {html}"
        );
    }

    #[test]
    fn a_screen_without_a_hint_shows_no_question_mark_and_holds_no_slot() {
        let html = render(false);
        assert!(!html.contains("info-button"), "{html}");
        assert_eq!(
            html.matches('<').count(),
            4,
            "the header and its h1 only: {html}"
        );
    }
}
