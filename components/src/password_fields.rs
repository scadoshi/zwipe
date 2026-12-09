//! Change password's fields, the same on the web and in the app: the current password with the
//! way out for someone who no longer knows it under it, then the new password, whose `?` explains
//! the rules, and its confirmation.

use dioxus::prelude::*;
use zwipe_ui::hint::HintTopic;
use zwipe_ui::screens::account::{FORGOT_PASSWORD, Field};
use zwipe_ui::text::sentence_case;

use crate::TextInput;
use crate::hint::open_topic;

/// The three password fields over `current`, `new` and `confirm`. `error` sits under the new
/// password; "Forgot your password?" calls `on_forgot`, and is off while `forgot_off`.
#[component]
pub fn PasswordFields(
    current: Signal<String>,
    new: Signal<String>,
    confirm: Signal<String>,
    error: Option<String>,
    forgot_off: bool,
    on_forgot: EventHandler<()>,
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
        button {
            class: "form-link",
            r#type: "button",
            disabled: forgot_off,
            onclick: move |_| on_forgot.call(()),
            {FORGOT_PASSWORD}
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forgot_sits_under_the_current_password_as_a_link() {
        let mut dom = VirtualDom::new(|| {
            use_context_provider(|| Signal::new(None::<HintTopic>));
            rsx! {
                PasswordFields {
                    current: Signal::new(String::new()),
                    new: Signal::new(String::new()),
                    confirm: Signal::new(String::new()),
                    error: None,
                    forgot_off: false,
                    on_forgot: |()| {},
                }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let current = html.find("current_password");
        let forgot = html.find("Forgot your password?");
        let new = html.find("new_password");
        assert!(current < forgot && forgot < new, "{html}");
        assert!(html.contains(r#"class="form-link""#), "{html}");
    }
}
