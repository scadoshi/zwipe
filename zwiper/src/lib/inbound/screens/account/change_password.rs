//! The Change password drawer.

use components::{
    AlertDialog, DialogAction, DockAction, DrawerSheet, PasswordFields, ResetLinkButton, icons,
    use_overlay_back,
};
use dioxus::prelude::*;
use zwipe_ui::screens::account::{Action, CANCEL, Dialog, Field, Sheet};

use super::driver::{Driver, use_field_sync};

/// The drawer that updates the user's password. The current password is
/// never judged here, so one that predates the policy can still be changed.
#[component]
pub fn ChangePasswordSheet(mut open: Signal<bool>) -> Element {
    let driver: Driver = use_context();
    let sheet = Sheet::Password;
    for field in sheet.fields() {
        use_field_sync(&driver, sheet, *field);
    }
    let confirm = use_callback(move |()| driver.dispatch(Action::ConfirmPassword));

    let model = driver.model.read();
    let is_loading = model.is_saving(sheet);
    let is_sending_reset = model.is_sending_reset();
    let submit_held = model.submit_held(sheet);
    let is_filled = model.is_filled(sheet);
    let save_label = model.save_label(sheet);
    let password_error = model.error(sheet, Field::NewPassword);
    drop(model);

    let dialog = Dialog::ConfirmPassword;
    let layer = use_overlay_back(open);
    rsx! {
        DrawerSheet {
            layer: layer(),
            open,
            title: sheet.title(),
            on_close: move |()| open.set(false),
            class: "password-sheet",
            // The reset link at the drawer's bottom left, Save at its bottom right.
            dock: rsx! {
                ResetLinkButton {
                    sending: is_sending_reset,
                    on_send: move |()| driver.dispatch(Action::ForgotPassword),
                }
                DockAction {
                    label: save_label,
                    icon: icons::CHECK,
                    disabled: is_loading || submit_held || !is_filled,
                    onclick: move |()| driver.dispatch(Action::Save(sheet)),
                }
            },
            div { class: "form-plain",
                PasswordFields {
                    current: driver.inputs.get(sheet, Field::CurrentPassword),
                    new: driver.inputs.get(sheet, Field::NewPassword),
                    confirm: driver.inputs.get(sheet, Field::ConfirmPassword),
                    error: password_error,
                }
            }
        }

        AlertDialog {
            open: driver.overlays.confirm_password,
            title: dialog.title(),
            actions: vec![
                DialogAction::Dismiss(CANCEL.into()),
                DialogAction::Confirm {
                    label: dialog.confirm().into(),
                    danger: false,
                    on_confirm: confirm,
                },
            ],
            {dialog.body()}
        }
    }
}
