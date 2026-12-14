//! Change password's fields and its reset link button, the same on the web and in the app: the
//! current password, the new password, whose `?` explains the rules, and its confirmation, with
//! the way out for someone who no longer knows the current one in the drawer's bottom row.

use dioxus::prelude::*;
use zwipe_ui::hint::HintTopic;
use zwipe_ui::screens::account::{EMAIL_RESET_LINK, Field};
use zwipe_ui::text::sentence_case;

use crate::hint::open_topic;
use crate::{Button, ButtonVariant, TextInput};

/// The three password fields over `current`, `new` and `confirm`. `error` sits under the new
/// password.
#[component]
pub fn PasswordFields(
    current: Signal<String>,
    new: Signal<String>,
    confirm: Signal<String>,
    error: Option<String>,
) -> Element {
    rsx! {
        TextInput {
            value: current,
            id: "current_password",
            name: "current-password",
            autocomplete: "current-password",
            label: Field::CurrentPassword.label(),
            input_type: "password",
        }
        TextInput {
            value: new,
            id: "new_password",
            name: "new-password",
            autocomplete: "new-password",
            label: Field::NewPassword.label(),
            input_type: "password",
            error: error.as_deref().map(sentence_case),
            on_info: open_topic(HintTopic::Password),
        }
        TextInput {
            value: confirm,
            id: "confirm_password",
            name: "confirm-password",
            autocomplete: "new-password",
            label: Field::ConfirmPassword.label(),
            input_type: "password",
        }
    }
}

/// "Email me a reset link", a gray text button for the drawer's bottom row beside Save: it calls
/// `on_send`, and is off while `sending`. Its wrapper keeps it out of the dock's rule for a text
/// button that is a dock's own child, which drops the button's fill.
#[component]
pub fn ResetLinkButton(sending: bool, on_send: EventHandler<()>) -> Element {
    rsx! {
        div { class: "reset-link",
            Button {
                variant: ButtonVariant::Action,
                disabled: sending,
                onclick: move |_| on_send.call(()),
                {EMAIL_RESET_LINK}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_new_password_follows_the_current_one_with_nothing_between() {
        let mut dom = VirtualDom::new(|| {
            use_context_provider(|| Signal::new(None::<HintTopic>));
            rsx! {
                PasswordFields {
                    current: Signal::new(String::new()),
                    new: Signal::new(String::new()),
                    confirm: Signal::new(String::new()),
                    error: None,
                }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let between = html
            .split_once("current_password")
            .and_then(|(_, rest)| rest.split_once("new_password"))
            .map(|(between, _)| between);
        assert!(
            between.is_some_and(|b| b.matches("<button").count() == 1
                && b.contains(r#"<button type="button" class="password-toggle-btn""#)),
            "only the current password's own Show button: {html}"
        );
        assert!(!html.contains(EMAIL_RESET_LINK), "{html}");
    }

    #[test]
    fn the_reset_link_is_a_gray_text_button() {
        let mut dom = VirtualDom::new(|| {
            rsx! {
                ResetLinkButton { sending: false, on_send: |()| {} }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("btn-action"), "{html}");
        assert!(!html.contains("btn-primary"), "{html}");
        assert!(html.contains("Email me a reset link"), "{html}");
    }
}
