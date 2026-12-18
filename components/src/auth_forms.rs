//! The signed-out forms, the same on the web and in the app: Log in, Create account and Forgot
//! password. Each is one column of plain fields with the labels on the left, a gray submit
//! across the column, and its ways onward as plain links under it. The submit is off until every
//! field holds text; Enter in a field submits once it does.
//! Once Create account or Forgot password went in, [`CheckEmail`] takes the form's place.

use dioxus::prelude::*;
use zwipe_core::domain::user::{email, username};
use zwipe_ui::check_email::{self, SentLine};
use zwipe_ui::hint::HintTopic;
use zwipe_ui::screens::{forgot_password, login, register};
use zwipe_ui::text::sentence_case;

use crate::hint::open_topic;
use crate::{Button, TextInput};

/// What a press on a signed-out form asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthPress {
    /// The form's submit, or Enter in a field.
    Submit,
    /// The Create account link.
    CreateAccount,
    /// The Forgot password link.
    ForgotPassword,
    /// The Back to log in link.
    Back,
}

/// The column: `children` as the fields, the submit reading `submit_label` and off while `off`
/// or until the form is `filled`, then `links`. Every press calls `on`, and so does Enter in a
/// field, filled or not, so an empty form says what it is missing.
#[component]
fn AuthForm(
    submit_label: &'static str,
    off: bool,
    filled: bool,
    on: EventHandler<AuthPress>,
    links: Vec<(&'static str, AuthPress)>,
    children: Element,
) -> Element {
    rsx! {
        div { class: "auth-form",
            form {
                class: "form-plain",
                novalidate: true,
                onsubmit: move |event| {
                    event.prevent_default();
                    on.call(AuthPress::Submit);
                },
                // The form's default button, which Enter in a field presses: first, so the
                // visible one held off never swallows Enter.
                button { r#type: "submit", hidden: true }
                {children}
                div { class: "form-submit",
                    Button {
                        disabled: off || !filled,
                        onclick: move |event: MouseEvent| {
                            event.prevent_default();
                            on.call(AuthPress::Submit);
                        },
                        {submit_label}
                    }
                }
            }
            AuthLinks { links, on }
        }
    }
}

/// The ways onward under a column, as plain links, each press calling `on`.
#[component]
fn AuthLinks(links: Vec<(&'static str, AuthPress)>, on: EventHandler<AuthPress>) -> Element {
    rsx! {
        div { class: "auth-links",
            for (label , press) in links {
                button {
                    key: "{label}",
                    class: "form-link",
                    r#type: "button",
                    onclick: move |_| on.call(press),
                    {label}
                }
            }
        }
    }
}

/// Check your email in a form's place: `line` with its masked address set apart, then Back to
/// log in, which calls `on` with [`AuthPress::Back`].
#[component]
pub fn CheckEmail(line: SentLine, on: EventHandler<AuthPress>) -> Element {
    rsx! {
        div { class: "auth-form",
            p { class: "auth-line",
                {line.lead}
                strong { "{line.address}" }
                {line.tail}
            }
            AuthLinks { links: vec![(check_email::BACK, AuthPress::Back)], on }
        }
    }
}

/// Log in over `identifier` and `password`, `filled` once both hold text, with `error` (why the
/// last login failed) under the password, beside the submit.
#[component]
pub fn LoginForm(
    identifier: Signal<String>,
    password: Signal<String>,
    #[props(default)] error: Option<String>,
    off: bool,
    filled: bool,
    submit_label: &'static str,
    on: EventHandler<AuthPress>,
) -> Element {
    rsx! {
        AuthForm {
            submit_label,
            off,
            filled,
            on,
            links: vec![
                (login::CREATE_ACCOUNT, AuthPress::CreateAccount),
                (login::FORGOT_PASSWORD, AuthPress::ForgotPassword),
            ],
            TextInput {
                value: identifier,
                id: "identity",
                name: "username",
                autocomplete: "username",
                label: login::Field::Identifier.label(),
            }
            TextInput {
                value: password,
                id: "password",
                name: "password",
                autocomplete: "current-password",
                label: login::Field::Password.label(),
                input_type: "password",
                error: error.as_deref().map(sentence_case),
            }
        }
    }
}

/// The fields Create account checks as they are typed, each `None` while it passes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegisterErrors {
    /// Under the username.
    pub username: Option<String>,
    /// Under the email.
    pub email: Option<String>,
    /// Under the password.
    pub password: Option<String>,
    /// Under the confirmation: that it differs from the password.
    pub confirm: Option<String>,
    /// Under the confirmation, beside the submit: why the last registration failed.
    pub failure: Option<String>,
}

/// Create account over its four fields, `filled` once all hold text; the password's `?`
/// explains the rules. `on_leave` is called with a field when focus leaves it, so its error
/// line can start showing.
#[component]
pub fn RegisterForm(
    username_value: Signal<String>,
    email_value: Signal<String>,
    password: Signal<String>,
    confirm: Signal<String>,
    errors: RegisterErrors,
    off: bool,
    filled: bool,
    submit_label: &'static str,
    on: EventHandler<AuthPress>,
    #[props(default)] on_leave: Option<EventHandler<register::Field>>,
) -> Element {
    let leave = move |field: register::Field| {
        move |_: FocusEvent| {
            if let Some(on_leave) = on_leave {
                on_leave.call(field);
            }
        }
    };
    let line = |error: Option<String>| error.as_deref().map(sentence_case);
    rsx! {
        AuthForm {
            submit_label,
            off,
            filled,
            on,
            links: vec![(register::BACK, AuthPress::Back)],
            TextInput {
                value: username_value,
                id: "username",
                maxlength: username::MAX_LENGTH,
                name: "username",
                autocomplete: "username",
                label: register::Field::Username.label(),
                error: line(errors.username),
                on_blur: leave(register::Field::Username),
            }
            TextInput {
                value: email_value,
                id: "email",
                maxlength: email::MAX_LENGTH,
                name: "email",
                autocomplete: "email",
                label: register::Field::Email.label(),
                input_type: "email",
                error: line(errors.email),
                on_blur: leave(register::Field::Email),
            }
            TextInput {
                value: password,
                id: "password",
                name: "new-password",
                autocomplete: "new-password",
                label: register::Field::Password.label(),
                input_type: "password",
                error: line(errors.password),
                on_blur: leave(register::Field::Password),
                on_info: open_topic(HintTopic::Password),
            }
            TextInput {
                value: confirm,
                id: "confirm_password",
                name: "confirm-password",
                autocomplete: "new-password",
                label: register::Field::ConfirmPassword.label(),
                input_type: "password",
                error: line(errors.confirm.or(errors.failure)),
                on_blur: leave(register::Field::ConfirmPassword),
            }
        }
    }
}

/// Forgot password over `email_value`, `filled` once it holds text, with `error` under it.
#[component]
pub fn ForgotForm(
    email_value: Signal<String>,
    error: Option<String>,
    off: bool,
    filled: bool,
    on: EventHandler<AuthPress>,
) -> Element {
    rsx! {
        AuthForm {
            submit_label: forgot_password::SEND,
            off,
            filled,
            on,
            links: vec![
                (forgot_password::BACK, AuthPress::Back),
                (forgot_password::CREATE_ACCOUNT, AuthPress::CreateAccount),
            ],
            TextInput {
                value: email_value,
                id: "email",
                label: forgot_password::EMAIL,
                input_type: "email",
                name: "email",
                autocomplete: "email",
                error: error.as_deref().map(sentence_case),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn log_in_is_two_plain_fields_a_submit_and_two_links() {
        let html = render(|| {
            rsx! {
                LoginForm {
                    identifier: Signal::new(String::new()),
                    password: Signal::new(String::new()),
                    off: false,
                    filled: true,
                    submit_label: login::LOG_IN,
                    on: |_| {},
                }
            }
        });
        assert!(
            html.contains(r#"<form class="form-plain" novalidate"#),
            "{html}"
        );
        assert!(html.contains(r#"<button type="submit" hidden"#), "{html}");
        assert_eq!(html.matches(r#"class="form-link""#).count(), 2, "{html}");
        let submit = html.find(">Log in<");
        let link = html.find(">Create account<");
        assert!(
            submit.is_some() && submit < link,
            "links under the submit: {html}"
        );
    }

    #[test]
    fn a_failed_login_says_why_under_the_password_in_error_red() {
        let html = render(|| {
            rsx! {
                LoginForm {
                    identifier: Signal::new("scotty".to_owned()),
                    password: Signal::new("wrong".to_owned()),
                    error: Some("Invalid credentials".to_owned()),
                    off: false,
                    filled: true,
                    submit_label: login::LOG_IN,
                    on: |_| {},
                }
            }
        });
        assert!(html.contains("input-error"), "{html}");
        let said = html.find(r#"class="message-error">Invalid credentials<"#);
        let submit = html.find(">Log in<");
        assert!(
            said.is_some() && said < submit,
            "the error sits above the submit: {html}"
        );
    }

    #[test]
    fn an_unfilled_form_holds_its_gray_submit() {
        let html = render(|| {
            rsx! {
                LoginForm {
                    identifier: Signal::new(String::new()),
                    password: Signal::new(String::new()),
                    off: false,
                    filled: false,
                    submit_label: login::LOG_IN,
                    on: |_| {},
                }
            }
        });
        assert!(html.contains(r#"<button class="btn" disabled"#), "{html}");
        assert!(!html.contains("btn-primary"), "{html}");
    }

    #[test]
    fn create_account_holds_its_submit_and_shows_each_error_under_its_field() {
        let html = render(|| {
            use_context_provider(|| Signal::new(None::<HintTopic>));
            rsx! {
                RegisterForm {
                    username_value: Signal::new(String::new()),
                    email_value: Signal::new(String::new()),
                    password: Signal::new(String::new()),
                    confirm: Signal::new(String::new()),
                    errors: RegisterErrors {
                        email: Some("not an email".to_owned()),
                        ..RegisterErrors::default()
                    },
                    off: true,
                    filled: true,
                    submit_label: register::CREATE_ACCOUNT,
                    on: |_| {},
                }
            }
        });
        assert!(html.contains("Not an email"), "{html}");
        assert!(html.contains("disabled"), "{html}");
        assert!(html.contains(">Back to log in<"), "{html}");
    }

    #[test]
    fn check_your_email_names_the_masked_address_then_the_way_back() {
        let html = render(|| {
            rsx! {
                CheckEmail { line: SentLine::reset("alice@example.com"), on: |_| {} }
            }
        });
        assert!(
            html.contains(
                r#"<p class="auth-line">If <strong>a***@example.com</strong> has an account"#
            ),
            "{html}"
        );
        assert!(!html.contains("<form"), "no form left: {html}");
        let said = html.find("auth-line");
        let back = html.find(">Back to log in<");
        assert!(said.is_some() && said < back, "{html}");
    }

    #[test]
    fn forgot_password_has_no_spinner() {
        let html = render(|| {
            rsx! {
                ForgotForm {
                    email_value: Signal::new(String::new()),
                    error: None,
                    off: true,
                    filled: true,
                    on: |_| {},
                }
            }
        });
        assert!(!html.contains("spinner"), "{html}");
        assert!(html.contains(">Send reset link<"), "{html}");
    }
}
