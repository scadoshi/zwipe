//! A load that failed, with the way to try it again: [`LoadFailed`] for a part of a page and
//! [`ScreenLoadFailed`] for a whole screen.

use dioxus::prelude::*;
use orangui::{Button, ButtonVariant};

/// The Retry button's label.
pub(crate) const RETRY: &str = "Retry";

/// `message` as centered muted text with a [`RETRY`] button under it, which
/// calls `on_retry`. `class` joins the block's own classes, for a host's
/// spacing.
#[component]
pub fn LoadFailed(
    message: &'static str,
    on_retry: EventHandler<()>,
    #[props(default)] class: &'static str,
) -> Element {
    rsx! {
        div { class: "message-empty load-failed {class}",
            span { class: "load-failed-line", {message} }
            Button {
                variant: ButtonVariant::Action,
                class: "load-failed-retry",
                onclick: move |_| on_retry.call(()),
                {RETRY}
            }
        }
    }
}

/// A whole screen that couldn't load, a swipe pile's card included: `message` as a bold heading
/// over a full-width [`RETRY`] button, which calls `on_retry`, centered where the screen's
/// content would be, as an empty screen's title and button are. A part of a page that couldn't
/// load is a [`LoadFailed`].
#[component]
pub fn ScreenLoadFailed(message: &'static str, on_retry: EventHandler<()>) -> Element {
    rsx! {
        div { class: "screen-load-failed content-enter",
            h2 { class: "screen-load-failed-title", {message} }
            crate::Button { onclick: move |_| on_retry.call(()), {RETRY} }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_form_s_own_headings_leave_the_failed_screen_s_heading_its_size() {
        let css = include_str!("../assets/screens/base.css");
        assert!(css.contains("\n.deck-form h2:not(.screen-load-failed-title) {"));
        assert!(!css.contains("\n.deck-form h2 {"));
    }

    #[test]
    fn the_message_is_plain_text_and_only_retry_is_a_button() {
        let html = crate::test_render::render(|| {
            rsx! {
                LoadFailed { message: "No luck", on_retry: move |()| {} }
            }
        });
        assert!(
            html.contains(r#"<span class="load-failed-line">No luck</span>"#),
            "{html}"
        );
        assert!(!html.contains("chip-note"), "{html}");
        assert_eq!(html.matches("<button").count(), 1, "{html}");
    }

    #[test]
    fn a_whole_screen_says_it_in_a_heading_over_the_one_full_width_button() {
        let html = crate::test_render::render(|| {
            rsx! {
                ScreenLoadFailed { message: "No luck", on_retry: move |()| {} }
            }
        });
        assert!(
            html.contains(r#"<h2 class="screen-load-failed-title">No luck</h2>"#),
            "{html}"
        );
        assert_eq!(html.matches("<button").count(), 1, "{html}");
        assert!(html.contains(RETRY), "{html}");
        for part in ["load-failed-line", "message-empty", "chip-note"] {
            assert!(!html.contains(part), "{part}: {html}");
        }
    }
}
