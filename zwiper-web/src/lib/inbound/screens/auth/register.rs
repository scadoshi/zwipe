//! Register: the shared Create account form under the screen's title. A
//! profile created hands Login the username and shows Check your email in the
//! form's place, whose Back to log in goes to Login in this screen's place.
//!
//! What the screen knows and does is `zwipe_ui::screens::register`; this
//! file draws its state and performs its effects.

use components::{AuthPress, CheckEmail, RegisterErrors, RegisterForm};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use dioxus_primitives::toast::{Toasts, use_toast};
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::http::contracts::auth::HttpRegisterUser;
use zwipe_core::http::contracts::metrics::AnonymousEventKind;
use zwipe_core::http::messages;
use zwipe_ui::account::Password;
use zwipe_ui::check_email;
use zwipe_ui::screens::register::{self, Action, Destination, Effect, Field, State};
use zwipe_ui::telemetry::vocabulary::{AuthScreen, Screen};
use zwipe_ui::write_repeat::FormAnswer;

use crate::inbound::chrome::toast::raise;
use crate::inbound::router::Route;
use crate::inbound::screens::auth::login::LoginPrefill;
use crate::inbound::screens::auth::pane::AuthPane;
use crate::inbound::session::{funnel, return_to};
use crate::inbound::shell::ScreenFrame;
use crate::inbound::telemetry;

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
                funnel::record(self.client, AnonymousEventKind::RegisterSubmitted);
                let request = HttpRegisterUser::new(&username, &email, password.read());
                spawn(async move {
                    let client = self.client.peek().clone();
                    // The same answer whether or not the email already has
                    // an account, so the screen says the same either way.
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
            Effect::Navigate(Destination::Previous) => go_back_or_login(self.navigator),
            Effect::Navigate(Destination::Login) => {
                self.navigator.replace(Route::Login {});
            }
            Effect::Toast(toast) => raise(self.toast, &toast),
        }
    }
}

/// Back in the browser's history, or to Login when this page was opened
/// straight from its address.
pub(super) fn go_back_or_login(navigator: Navigator) {
    if navigator.can_go_back() {
        navigator.go_back();
    } else {
        navigator.replace(Route::Login {});
    }
}

/// Hands every change to `input` to the model as the action `edit` builds.
fn use_field_sync(driver: &Driver, input: Signal<String>, edit: fn(String) -> Action) {
    let driver = *driver;
    use_effect(move || driver.dispatch(edit(input())));
}

/// Create account. Each field starts showing its error line once focus has
/// left it holding text, or after a submit attempt, and rechecks on every change.
/// Return in any field runs `Create account`.
#[component]
pub fn Register() -> Element {
    telemetry::use_telemetry_screen(Screen::Auth(AuthScreen::Register));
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

    let client = driver.client;
    use_hook(|| funnel::record(client, AnonymousEventKind::RegisterViewed));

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

    // A signed-out Send to lands here, its card page saved for the sign-in.
    let from_send_to = use_hook(return_to::asks_for_send_to);

    rsx! {
        ScreenFrame { title: title.to_string(), titled: true,
            AuthPane { title: title.to_string(),
                if sent_line.is_none() && from_send_to {
                    p { class: "auth-line", "Send to needs an account." }
                }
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
