//! Create account: the shared form under the screen's title, Check your email in its place once
//! the account went in.

use components::{AuthPress, CheckEmail, RegisterErrors, RegisterForm, Toasts, use_toast};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::http::contracts::auth::HttpRegisterUser;
use zwipe_core::http::contracts::metrics::AnonymousEventKind;
use zwipe_core::http::messages;
use zwipe_ui::account::Password;
use zwipe_ui::check_email;
use zwipe_ui::screens::register::{self, Action, Destination, Effect, Field, State};
use zwipe_ui::write_repeat::FormAnswer;

use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::telemetry::anonymous;
use crate::inbound::components::ui_toast;
use crate::inbound::router::Router;
use crate::inbound::screens::auth::login::LoginPrefill;

/// Register's model with the handles that perform its effects. Copy, so
/// every handler and task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    username: Signal<String>,
    email: Signal<String>,
    password: Signal<String>,
    confirm_password: Signal<String>,
    navigator: Navigator,
    toast: Toasts,
    client: Signal<ZwipeClient>,
    login_prefill: Signal<Option<String>>,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns.
    fn dispatch(self, action: Action) {
        let mut model = self.model;
        let effects = model.write().update(action);
        for effect in effects {
            self.perform(effect);
        }
    }

    fn perform(self, effect: Effect) {
        match effect {
            Effect::Register {
                ticket,
                username,
                email,
                password,
            } => {
                // Funnel: a validated submit is going to the server (success
                // or not, registration success itself lands in user_events).
                anonymous::record_anonymous_event(
                    self.client,
                    AnonymousEventKind::RegisterSubmitted,
                );
                let request = HttpRegisterUser::new(&username, &email, password.read());
                spawn(async move {
                    let client = self.client.peek().clone();
                    let reply = match client.register(request).await {
                        Ok(_) => Action::Registered { ticket },
                        Err(e) => {
                            tracing::warn!("register failed: {e}");
                            // A taken username after a lost answer may be this account; the
                            // screen picks the line.
                            let answer = if matches!(e, ClientError::Network(_)) {
                                FormAnswer::Network
                            } else if matches!(&e, ClientError::Conflict(m) if m == messages::USERNAME_TAKEN)
                            {
                                FormAnswer::RepeatRefused
                            } else {
                                FormAnswer::Other
                            };
                            Action::Failed {
                                ticket,
                                answer,
                                message: e.to_user_message(),
                            }
                        }
                    };
                    self.dispatch(reply);
                });
            }
            Effect::ClearPasswords => {
                let (mut password, mut confirm) = (self.password, self.confirm_password);
                password.set(String::new());
                confirm.set(String::new());
            }
            Effect::Prefill(username) => {
                let mut login_prefill = self.login_prefill;
                login_prefill.set(Some(username));
            }
            Effect::Navigate(Destination::Previous) => self.navigator.go_back(),
            Effect::Navigate(Destination::Login) => {
                self.navigator.replace(Router::Login {});
            }
            Effect::Toast(toast) => ui_toast::raise(self.toast, toast),
        }
    }
}

/// Hands every change to `input` to the model as the action `edit` builds.
fn use_field_sync(driver: &Driver, input: Signal<String>, edit: fn(String) -> Action) {
    let driver = *driver;
    use_effect(move || driver.dispatch(edit(input())));
}

/// Registration form screen for creating new user accounts.
#[component]
pub fn Register() -> Element {
    let LoginPrefill(login_prefill) = use_context();
    let driver = Driver {
        model: use_signal(State::new),
        username: use_signal(String::new),
        email: use_signal(String::new),
        password: use_signal(String::new),
        confirm_password: use_signal(String::new),
        navigator: use_navigator(),
        toast: use_toast(),
        client: use_context(),
        login_prefill,
    };

    // Funnel: register screen reached (once per mount; distinct-session
    // counting on the server dedupes revisits).
    let client = driver.client;
    use_hook(|| anonymous::record_anonymous_event(client, AnonymousEventKind::RegisterViewed));

    use_field_sync(&driver, driver.username, Action::EditUsername);
    use_field_sync(&driver, driver.email, Action::EditEmail);
    use_field_sync(&driver, driver.password, |value| {
        Action::EditPassword(Password::new(value))
    });
    use_field_sync(&driver, driver.confirm_password, |value| {
        Action::EditConfirm(Password::new(value))
    });

    let model = driver.model.read();
    let is_loading = model.is_loading();
    let is_filled = model.is_filled();
    let submit_held = model.submit_held();
    let submit_label = model.submit_label();
    let username_error = model.error(Field::Username);
    let email_error = model.error(Field::Email);
    let password_error = model.error(Field::Password);
    let confirm_error = model.error(Field::ConfirmPassword);
    let failure = model.failure().map(str::to_owned);
    let sent_line = model.sent_line();
    drop(model);
    let title = if sent_line.is_some() {
        check_email::TITLE
    } else {
        register::TITLE
    };

    rsx! {
        div { class: "screen",
            ScreenHeader { title }
            div { class: "screen-content content-enter",
                if let Some(line) = sent_line {
                    CheckEmail { line, on: move |_| driver.dispatch(Action::Back) }
                } else {
                    RegisterForm {
                        username_value: driver.username,
                        email_value: driver.email,
                        password: driver.password,
                        confirm: driver.confirm_password,
                        errors: RegisterErrors {
                            username: username_error,
                            email: email_error,
                            password: password_error,
                            confirm: confirm_error,
                            failure,
                        },
                        off: is_loading || submit_held,
                        filled: is_filled,
                        submit_label,
                        on_leave: move |field| driver.dispatch(Action::Left(field)),
                        on: move |press| {
                            driver
                                .dispatch(
                                    if press == AuthPress::Submit { Action::Submit } else { Action::Back },
                                );
                        },
                    }
                }
            }
        }
    }
}
