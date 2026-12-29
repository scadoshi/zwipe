//! The Delete account dialog: a five second countdown, the password, then
//! the delete.

use components::{ActionButton, AlertDialog, DialogAction, TextInput, use_hold_countdown};
use dioxus::prelude::*;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::secret::Secret;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::http::contracts::auth::HttpDeleteUser;
use zwipe_ui::account;
use zwipe_ui::screens::account::{CANCEL, DELETE_FAILED, DELETE_PASSWORD, Dialog};
use zwipe_ui::timing::DELETE_COUNTDOWN;

use crate::inbound::chrome::authed::use_authed;
use crate::inbound::session::logout;

/// The dialog. Delete stays disabled through the countdown but not for an
/// empty password, which the server rejects. A delete that goes through logs
/// out, and the auth gate shows Login; one that fails toasts and leaves the
/// dialog open.
#[component]
pub(super) fn DeleteAccountDialog(open: Signal<bool>) -> Element {
    let session: Signal<Option<Session>> = use_context();
    let client: Signal<ZwipeClient> = use_context();
    let authed = use_authed();
    let countdown = use_hold_countdown(
        open,
        u8::try_from(DELETE_COUNTDOWN.as_secs()).unwrap_or(u8::MAX),
    );
    let mut password = use_signal(String::new);

    use_effect(move || {
        // Opening and closing both start the form over.
        let _open = open();
        password.set(String::new());
    });

    let label = use_memo(move || account::delete_label(u64::from(countdown())));
    let counting = use_memo(move || countdown() > 0);
    let delete = ActionButton::new("Delete")
        .danger()
        .live_label(label)
        .disabled(counting)
        .busy("Deleting…", move || {
            let password = password();
            async move {
                let deleted = authed
                    .try_run_saying(
                        "delete_account",
                        |e| e.password_message_or(DELETE_FAILED),
                        |c, s| async move {
                            c.delete_user(
                                HttpDeleteUser {
                                    password: Secret::new(password),
                                },
                                &s,
                            )
                            .await
                        },
                    )
                    .await
                    .is_ok();
                if deleted {
                    logout::logout(session, client);
                }
                deleted
            }
        });

    rsx! {
        AlertDialog {
            open,
            title: Dialog::DeleteAccount.title(),
            actions: vec![DialogAction::Dismiss(CANCEL.into()), delete.into()],
            {Dialog::DeleteAccount.body()}
            div { class: "form-plain dialog-field",
                TextInput {
                    value: password,
                    id: "delete_password",
                    input_type: "password".to_string(),
                    autocomplete: "current-password",
                    label: DELETE_PASSWORD,
                }
            }
        }
    }
}
