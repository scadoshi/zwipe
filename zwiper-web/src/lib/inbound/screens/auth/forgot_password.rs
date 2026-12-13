//! Forgot password: the shared form under the screen's title. A sent link
//! hands Login the email and shows Check your email in the form's place,
//! whose Back to log in goes to Login in this screen's place.
//!
//! The reset itself happens on the website, from the emailed link. What the
//! screen knows and does is `zwipe_ui::screens::forgot_password`; this file
//! draws its state and performs its effects.

use components::{AuthPress, CheckEmail, ForgotForm, TOAST_NORMAL};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use dioxus_primitives::toast::{ToastOptions, Toasts, use_toast};
use zwipe_client::ZwipeClient;
use zwipe_core::http::contracts::auth::HttpRequestPasswordReset;
use zwipe_ui::check_email;
use zwipe_ui::screens::forgot_password::{self, Action, Destination, Effect, State};
use zwipe_ui::telemetry::vocabulary::{AuthScreen, Screen};

use crate::inbound::router::Route;
use crate::inbound::screens::auth::login::LoginPrefill;
use crate::inbound::screens::auth::pane::AuthPane;
use crate::inbound::screens::auth::register::go_back_or_login;
use crate::inbound::shell::ScreenFrame;
use crate::inbound::telemetry;

/// Forgot password's model with the handles that perform its effects. Copy,
/// so every handler and task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    email: Signal<String>,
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
            Effect::RequestReset { ticket, email } => {
                let request = HttpRequestPasswordReset::new(&email);
                spawn(async move {
                    let client = self.client.peek().clone();
                    // The answer never says whether the address has an
                    // account.
                    let reply = match client.request_password_reset(request).await {
                        Ok(()) => Action::Sent { ticket },
                        Err(e) => {
                            tracing::warn!("password reset request failed: {e}");
                            self.toast.error(
                                components::carry_title(&e.to_user_message()),
                                ToastOptions::default().duration(TOAST_NORMAL),
                            );
                            Action::Failed { ticket }
                        }
                    };
                    self.dispatch(reply);
                });
            }
            Effect::Prefill(email) => {
                let mut login_prefill = self.login_prefill;
                login_prefill.set(Some(email));
            }
            Effect::Navigate(Destination::Previous) => go_back_or_login(self.navigator),
            Effect::Navigate(Destination::Login) => {
                self.navigator.replace(Route::Login {});
            }
            Effect::Navigate(Destination::Register) => {
                self.navigator.push(Route::Register {});
            }
        }
    }
}

/// Reset password: asks for an email, then shows Check your email in the
/// form's place. Return in the field runs `Send reset link`.
#[component]
pub fn ForgotPassword() -> Element {
    telemetry::use_telemetry_screen(Screen::Auth(AuthScreen::ForgotPassword));
    let LoginPrefill(login_prefill) = use_context();
    let driver = Driver {
        model: use_signal(State::new),
        email: use_signal(String::new),
        navigator: use_navigator(),
        toast: use_toast(),
        client: use_context(),
        login_prefill,
    };

    use_effect(move || {
        let value = (driver.email)();
        driver.dispatch(Action::EditEmail(value));
    });

    let model = driver.model.read();
    let is_loading = model.is_loading();
    let is_filled = model.is_filled();
    let submit_held = model.submit_held();
    let email_error = model.error();
    let sent_line = model.sent_line();
    drop(model);
    let title = if sent_line.is_some() {
        check_email::TITLE
    } else {
        forgot_password::TITLE
    };

    rsx! {
        ScreenFrame { title: title.to_string(), titled: true,
            AuthPane { title: title.to_string(),
                if let Some(line) = sent_line {
                    CheckEmail { line, on: move |_| driver.dispatch(Action::Back) }
                } else {
                    ForgotForm {
                        email_value: driver.email,
                        error: email_error,
                        off: is_loading || submit_held,
                        filled: is_filled,
                        on: move |press| {
                            driver
                                .dispatch(
                                    match press {
                                        AuthPress::Submit => Action::Submit,
                                        AuthPress::CreateAccount => Action::CreateProfile,
                                        AuthPress::ForgotPassword | AuthPress::Back => Action::Back,
                                    },
                                );
                        },
                    }
                }
            }
        }
    }
}
