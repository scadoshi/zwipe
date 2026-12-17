//! Account: the shared Account and Danger zone lists, the change sheets and the Delete account
//! dialog. Log out lives in the nav; the version, website and privacy policy live on About.

mod change_field;
mod change_password;
mod delete_account;
mod verification;

use chrono::Utc;
use components::{AccountLists, AccountShown};
use dioxus::prelude::*;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_ui::account::pending_note;
use zwipe_ui::screens::account::{Pending, Sheet};
use zwipe_ui::telemetry::vocabulary::{ProfileScreen, Screen};

use crate::inbound::chrome::one_time_hint::{OneTimeHint, OneTimeHintDialog, use_one_time_hint};
use crate::inbound::screens::account::change_field::ChangeFieldSheet;
use crate::inbound::screens::account::change_password::ChangePasswordSheet;
use crate::inbound::screens::account::delete_account::DeleteAccountDialog;
use crate::inbound::screens::account::verification::{PendingActions, VerificationActions};
use crate::inbound::session::ensure_fresh::ensure_fresh;
use crate::inbound::shell::ScreenFrame;
use crate::inbound::telemetry;

/// The three change drawers, open, as the rendered tests check their forms.
#[cfg(test)]
#[component]
pub(crate) fn OpenChangeDrawers() -> Element {
    let username = use_signal(|| true);
    let email = use_signal(|| true);
    let password = use_signal(|| true);
    rsx! {
        ChangeFieldSheet { sheet: Sheet::Username, open: username }
        ChangeFieldSheet { sheet: Sheet::Email, open: email }
        ChangePasswordSheet { open: password }
    }
}

/// The account screen. Every visit fetches the user once with the session as
/// it is, so the verification badge is current without logging in again; a
/// failed fetch is only logged.
#[component]
pub fn Account() -> Element {
    telemetry::use_telemetry_screen(Screen::Profile(ProfileScreen::Main));
    let mut session: Signal<Option<Session>> = use_context();
    let client: Signal<ZwipeClient> = use_context();
    let hint_open = use_one_time_hint(OneTimeHint::Profile);
    let mut delete_open = use_signal(|| false);
    let mut username_open = use_signal(|| false);
    let mut email_open = use_signal(|| false);
    let mut password_open = use_signal(|| false);

    use_hook(move || {
        if session.peek().is_none() {
            return;
        }
        spawn(async move {
            // The stored session holds no access token on a first load, so it is freshened
            // before the user is asked for.
            let fetched = match ensure_fresh(session, client).await {
                Ok(current) => {
                    let http = client.peek().clone();
                    http.fetch_user(&current).await
                }
                Err(e) => Err(e),
            };
            match fetched {
                Ok(user) => {
                    let latest = session.peek().clone();
                    if let Some(mut latest) = latest {
                        latest.user = user;
                        session.set(Some(latest));
                    }
                }
                Err(e) => tracing::warn!("account user fetch failed: {e}"),
            }
        });
    });

    rsx! {
        ScreenFrame {
            title: "Account",
            on_hint: move |()| {
                let mut hint_open = hint_open;
                hint_open.set(true);
            },
            div { class: "screen-content content-enter",
                if let Some(s) = session().as_ref() {
                    AccountLists {
                        shown: AccountShown {
                            username: s.user.username.to_string(),
                            email: s.user.email.to_string(),
                            verified: s.user.email_verified_at.is_some(),
                            pending: s.user.pending_email.as_ref().map(|email| Pending {
                                email: email.to_string(),
                                note: s.user.pending_email_expires_at.map(|at| pending_note(at, Utc::now())),
                            }),
                        },
                        pending_actions: rsx! {
                            if let Some(email) = s.user.pending_email.as_ref() {
                                PendingActions { email: email.to_string() }
                            }
                        },
                        verification_actions: rsx! { VerificationActions {} },
                        on_username: move |()| username_open.set(true),
                        on_email: move |()| email_open.set(true),
                        on_password: move |()| password_open.set(true),
                        on_delete: move |()| delete_open.set(true),
                    }
                }
            }
        }
        OneTimeHintDialog { hint: OneTimeHint::Profile, open: hint_open }
        DeleteAccountDialog { open: delete_open }
        ChangeFieldSheet { sheet: Sheet::Username, open: username_open }
        ChangeFieldSheet { sheet: Sheet::Email, open: email_open }
        ChangePasswordSheet { open: password_open }
    }
}
