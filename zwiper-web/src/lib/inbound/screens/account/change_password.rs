//! The Change password drawer, along the right edge at every width, with its
//! confirm dialog stacked on top.

use components::icons::{CHECK, DockIcon};
use components::keys::{SHEET_ENTER, use_sheet_focus};
use components::{
    AlertDialog, DialogAction, DrawerSheet, PasswordFields, ResetLinkButton, TOAST_NORMAL,
    TOAST_QUICK, use_overlay_back,
};
use dioxus::prelude::*;
use dioxus_primitives::toast::{ToastOptions, use_toast};
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::http::contracts::auth::{HttpChangePassword, HttpRequestPasswordReset};
use zwipe_core::http::messages;
use zwipe_ui::account;
use zwipe_ui::screens::account::{Field, PASSWORD_FAILED, RESET_LINK_SENT, Sheet};
use zwipe_ui::telemetry::vocabulary::{ProfileScreen, Screen};
use zwipe_ui::write_repeat::{self, FormAnswer, FormRepeat};

use crate::inbound::chrome::authed::use_authed;
use crate::inbound::chrome::enter_submit::EnterSubmit;
use crate::inbound::telemetry;

/// Current, new and confirm. Only the new password is judged, once it or the
/// confirmation has held text or after an attempt; the current one never
/// is, so a password from before the policy can still be changed. `Save
/// changes` (or Enter) opens the confirm dialog, whose `Confirm` checks again
/// and sends. This device stays signed in. `Email me a reset link`, left of
/// Save, emails the account a reset link, as the signed-out screen does, for
/// a user who no longer knows the current one.
#[component]
pub(super) fn ChangePasswordSheet(mut open: Signal<bool>) -> Element {
    telemetry::use_telemetry_screen(Screen::Profile(ProfileScreen::ChangePassword));
    // The first field takes focus as the sheet opens, and the button that opened it gets it back.
    use_sheet_focus(open.into(), ".bottom-sheet.show #current_password");
    let authed = use_authed();
    let toast = use_toast();
    let client: Signal<ZwipeClient> = use_context();
    let session: Signal<Option<Session>> = use_context();

    let mut current = use_signal(String::new);
    let mut new_password = use_signal(String::new);
    let mut confirm = use_signal(String::new);
    let mut submit_attempted = use_signal(|| false);
    let mut show_confirm = use_signal(|| false);
    let mut is_loading = use_signal(|| false);
    // Which opening of the drawer this is, so a late reply can tell it was opened again.
    let mut opening = use_signal(|| 0_u32);

    let mut clear = move || {
        current.set(String::new());
        new_password.set(String::new());
        confirm.set(String::new());
    };
    use_effect(move || {
        // Opening and closing both start the form over.
        let _open = open();
        let last = *opening.peek();
        opening.set(last.wrapping_add(1));
        clear();
        submit_attempted.set(false);
    });

    let error_now = move |attempted: bool| {
        account::change_password_error(
            &current.peek(),
            &new_password.peek(),
            &confirm.peek(),
            attempted,
        )
    };
    let attempted = submit_attempted();
    let password_error = line(&current(), &new_password(), &confirm(), attempted);
    // Save waits while a field is empty or the line shows: a broken rule or a mismatch.
    let held = password_error.is_some() || !filled(&current(), &new_password(), &confirm());

    let mut ask_to_confirm = move || {
        if *is_loading.peek() {
            return;
        }
        // Enter while Save is off does nothing, as Save itself does.
        if !filled(&current.peek(), &new_password.peek(), &confirm.peek()) {
            return;
        }
        submit_attempted.set(true);
        if error_now(true).is_none() {
            show_confirm.set(true);
        }
    };

    // Whether an earlier change's answer was lost, so the next failure says it may have gone through.
    let mut repeat = use_signal(FormRepeat::<account::PasswordChange>::new);
    let send = use_callback(move |()| {
        submit_attempted.set(true);
        if error_now(true).is_some() {
            return;
        }
        let request = HttpChangePassword::new(&current.peek(), &new_password.peek());
        let sent = account::PasswordChange {
            current: account::Password::new(current.peek().as_str()),
            new: account::Password::new(new_password.peek().as_str()),
        };
        is_loading.set(true);
        let sent_in = *opening.peek();
        spawn(async move {
            let changed = authed
                .try_run_quiet("change_password", |c, s| async move {
                    c.change_password(request, &s).await
                })
                .await;
            let answer = if changed.is_ok() {
                FormAnswer::Done
            } else if matches!(changed, Err(ClientError::Network(_))) {
                FormAnswer::Network
            } else if matches!(&changed, Err(ClientError::Unauthorized(m)) if m == messages::INVALID_CREDENTIALS)
            {
                FormAnswer::RepeatRefused
            } else {
                FormAnswer::Other
            };
            let note = repeat.write().settle(sent, answer);
            if let Err(e) = &changed {
                let text = note.map_or_else(
                    || e.password_message_or(PASSWORD_FAILED),
                    |_| write_repeat::PASSWORD_UNCONFIRMED.to_owned(),
                );
                toast.error(
                    components::carry_title(&text),
                    ToastOptions::default().duration(TOAST_NORMAL),
                );
            } else {
                toast.success(
                    "Password changed".to_string(),
                    ToastOptions::default().duration(TOAST_QUICK),
                );
                if *opening.peek() == sent_in {
                    clear();
                    submit_attempted.set(false);
                    open.set(false);
                }
            }
            is_loading.set(false);
        });
    });

    let mut sending_reset = use_signal(|| false);
    let forgot = use_callback(move |()| {
        if *sending_reset.peek() {
            return;
        }
        let Some(email) = session.peek().as_ref().map(|s| s.user.email.to_string()) else {
            return;
        };
        sending_reset.set(true);
        let request = HttpRequestPasswordReset::new(&email);
        let sent_in = *opening.peek();
        spawn(async move {
            let client = client.peek().clone();
            match client.request_password_reset(request).await {
                Ok(()) => {
                    toast.success(
                        components::carry_title(&format!("{RESET_LINK_SENT} {email}")),
                        ToastOptions::default().duration(TOAST_NORMAL),
                    );
                    if *opening.peek() == sent_in {
                        open.set(false);
                    }
                }
                Err(e) => {
                    tracing::warn!("password reset request failed: {e}");
                    toast.error(
                        components::carry_title(&e.to_user_message()),
                        ToastOptions::default().duration(TOAST_NORMAL),
                    );
                }
            }
            sending_reset.set(false);
        });
    });

    let layer = use_overlay_back(open);

    rsx! {
        DrawerSheet {
            layer: layer(),
            open,
            title: "Change password",
            on_close: move |()| open.set(false),
            class: "password-sheet",
            // The reset link at the drawer's bottom left, Save at its bottom right.
            dock: rsx! {
                ResetLinkButton {
                    sending: sending_reset(),
                    on_send: move |()| forgot.call(()),
                }
                button {
                    class: "action-dock-btn {SHEET_ENTER}",
                    "aria-label": if is_loading() { "Saving…" } else { "Save changes" },
                    disabled: is_loading() || held,
                    onclick: move |_| ask_to_confirm(),
                    DockIcon { path: CHECK }
                }
            },
            form {
                class: "form-plain",
                novalidate: true,
                onsubmit: move |event| {
                    event.prevent_default();
                    ask_to_confirm();
                },
                EnterSubmit {}
                PasswordFields {
                    current,
                    new: new_password,
                    confirm,
                    error: password_error,
                }
            }
        }
        AlertDialog {
            open: show_confirm,
            title: "Change password?",
            actions: vec![
                DialogAction::Dismiss("Cancel".into()),
                DialogAction::Confirm {
                    label: "Change password".into(),
                    danger: false,
                    on_confirm: send,
                },
            ],
            "This logs you out on all other devices."
        }
    }
}

/// Whether the current, new and confirm boxes all hold text.
fn filled(current: &str, new: &str, confirm: &str) -> bool {
    Sheet::Password.is_filled(|field| {
        if field == Field::CurrentPassword {
            current
        } else if field == Field::NewPassword {
            new
        } else {
            confirm
        }
    })
}

/// The line under the new password: judged while either box holds text, and once a
/// submit was tried.
fn line(current: &str, new: &str, confirm: &str, attempted: bool) -> Option<String> {
    (!new.is_empty() || !confirm.is_empty() || attempted)
        .then(|| account::change_password_error(current, new, confirm, attempted))
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_breaker_or_a_mismatch_holds_save() {
        assert!(
            line("old", "abcdef1!", "abcdef1!", false).is_some(),
            "missing uppercase"
        );
        assert!(
            line("old", "Abcdef1!", "Abcdef1?", false).is_some(),
            "mismatch"
        );
        assert!(
            line("old", "Abcdef1!", "Abcdef1!", false).is_none(),
            "a good pair"
        );
        assert!(line("", "", "", false).is_none(), "nothing typed yet");
    }
}
