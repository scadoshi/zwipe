//! A load that failed, with the way to try it again.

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
