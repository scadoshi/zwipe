//! The screen's title: at the top of its content, or in the header bar over it where the header
//! carries it (a phone's), on web and in the app.

use dioxus::prelude::*;

use crate::{GhostText, InfoButton};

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

/// Whether the header bar over the screen carries its section title, which the screen's shell
/// provides: true for a phone's header, false for a wide window's nav. While it does, the
/// section's title is [`HeaderTitle`] in the bar and the page draws no heading of its own for it.
/// A name (a deck's, a card's, a guide's) is no section title and stays on the page at every
/// width.
#[derive(Clone, Copy, PartialEq)]
pub struct TitleInHeader(pub ReadSignal<bool>);

impl std::fmt::Debug for TitleInHeader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TitleInHeader").finish_non_exhaustive()
    }
}

/// Whether the header bar carries the screen's section title ([`TitleInHeader`]), kept current
/// as the window crosses the header's breakpoint. False where no shell provides one.
#[must_use]
pub fn use_title_in_header() -> bool {
    try_use_context::<TitleInHeader>().is_some_and(|TitleInHeader(held)| held())
}

/// A section's title in the header bar: the screen's one `h1`, centered between the bar's left
/// buttons and its menu, with the screen's `?` (`on_hint`) right after it. A long title ends in
/// an ellipsis and never pushes the buttons; the `?` always shows. Not a link.
///
/// `mirrors_page` is for a page that keeps its own `h1` in its markup at every width and only
/// hides it from view while the bar shows the title (zwipe.net's prerendered pages): the bar's
/// copy is then plain text kept from screen readers, so the page still has one heading.
///
/// With `ghost` the screen is loading: the heading holds a bar the title's length in its place,
/// as a skeleton shows no words.
#[component]
pub fn HeaderTitle(
    title: String,
    #[props(default)] on_hint: Option<Callback<()>>,
    #[props(default)] mirrors_page: bool,
    #[props(default)] ghost: bool,
) -> Element {
    rsx! {
        div { class: "header-title",
            if ghost && mirrors_page {
                p { class: "header-title-text", "aria-hidden": "true", TitleGhost { title } }
            } else if ghost {
                h1 { class: "header-title-text", TitleGhost { title } }
            } else if mirrors_page {
                p { class: "header-title-text", "aria-hidden": "true", "{title}" }
            } else {
                h1 { class: "header-title-text", "{title}" }
            }
            if let Some(open) = on_hint {
                InfoButton { onclick: move |_| open.call(()) }
            }
        }
    }
}

/// The screen's one `h1` at the top of its content, on the content's own left
/// edge, with the screen's `?` right after it when the screen has a hint. A
/// long title wraps; it is never cut off. Where the header carries a
/// section's title ([`TitleInHeader`]) the host draws [`HeaderTitle`] there
/// instead. With `ghost` the heading is a bar the title's length, as [`HeaderTitle`]'s.
#[component]
pub fn ScreenTitle(
    title: String,
    #[props(default)] on_hint: Option<Callback<()>>,
    #[props(default)] ghost: bool,
    children: Element,
) -> Element {
    rsx! {
        header { class: "screen-title",
            if ghost {
                h1 { class: "screen-title-text", TitleGhost { title } }
            } else {
                h1 { class: "screen-title-text", "{title}" }
            }
            if let Some(open) = on_hint {
                InfoButton { onclick: move |_| open.call(()) }
            }
            {children}
        }
    }
}

/// A loading title's bar, as long as `title`.
#[component]
fn TitleGhost(title: String) -> Element {
    let chars = u16::try_from(title.chars().count()).unwrap_or(u16::MAX);
    rsx! {
        GhostText { chars }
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

    /// Renders the Settings title in the header bar, with a `?` when `hinted`.
    fn render_in_header(hinted: bool) -> String {
        let mut dom = VirtualDom::new_with_props(
            |hinted: bool| {
                let on_hint = hinted.then(|| Callback::new(|()| {}));
                rsx! { HeaderTitle { title: "Settings", on_hint } }
            },
            hinted,
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_header_title_is_a_plain_heading_with_its_question_mark_after_it() {
        let html = render_in_header(true);
        let heading = html.find(r#"<h1 class="header-title-text">Settings</h1>"#);
        let hint = html.find(r#"class="info-button""#);
        assert!(
            heading.zip(hint).is_some_and(|(h, q)| h < q),
            "the ? sits right after the title: {html}"
        );
        assert!(!html.contains("<a"), "the title is not a link: {html}");
        let bare = render_in_header(false);
        assert!(!bare.contains("info-button"), "{bare}");
    }

    #[test]
    fn a_loading_title_is_a_bar_its_length_with_no_words() {
        let mut dom = VirtualDom::new(|| {
            rsx! {
                HeaderTitle { title: "Sol Ring", ghost: true }
                ScreenTitle { title: "Sol Ring", ghost: true }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let bar = r#"<span class="skeleton-bar ghost-text" style="width: 8ch"></span></h1>"#;
        assert!(
            html.contains(&format!(r#"<h1 class="header-title-text">{bar}"#)),
            "{html}"
        );
        assert!(
            html.contains(&format!(r#"<h1 class="screen-title-text">{bar}"#)),
            "{html}"
        );
        assert!(!html.contains("Sol Ring"), "{html}");
    }

    #[test]
    fn a_loading_title_that_mirrors_the_page_s_heading_adds_no_second_one() {
        let mut dom = VirtualDom::new(|| {
            rsx! { HeaderTitle { title: "NEO", mirrors_page: true, ghost: true } }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(!html.contains("<h1"), "{html}");
        assert!(
            html.contains(r#"class="skeleton-bar ghost-text""#),
            "{html}"
        );
        assert!(!html.contains("NEO"), "no words while it loads: {html}");
    }

    #[test]
    fn without_a_shell_the_header_carries_no_title() {
        let mut dom = VirtualDom::new(|| {
            let held = use_title_in_header();
            rsx! { "{held}" }
        });
        dom.rebuild_in_place();
        assert_eq!(dioxus_ssr::render(&dom), "false");
    }

    #[test]
    fn a_shell_s_header_carries_the_title_while_it_says_so() {
        let mut dom = VirtualDom::new(|| {
            let held = use_signal(|| true);
            use_context_provider(|| TitleInHeader(held.into()));
            rsx! { Probe {} }
        });
        dom.rebuild_in_place();
        assert_eq!(dioxus_ssr::render(&dom), "true");
    }

    #[component]
    fn Probe() -> Element {
        let held = use_title_in_header();
        rsx! { "{held}" }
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
