//! Change password bottom sheet.

use components::{
    ActionDock, AlertDialog, BottomSheet, DialogAction, DockAction, DockPlace, PasswordFields,
    icons,
};
use dioxus::prelude::*;
use zwipe_ui::screens::account::{Action, CANCEL, Dialog, Field, Sheet};

use super::driver::{Driver, use_field_sync};

/// Bottom sheet for updating the user's password. The current password is
/// never judged here, so one that predates the policy can still be changed.
#[component]
pub fn ChangePasswordSheet(open: Signal<bool>) -> Element {
    let driver: Driver = use_context();
    let sheet = Sheet::Password;
    for field in sheet.fields() {
        use_field_sync(&driver, sheet, *field);
    }
    let confirm = use_callback(move |()| driver.dispatch(Action::ConfirmPassword));

    let model = driver.model.read();
    let is_loading = model.is_saving(sheet);
    let submit_held = model.submit_held(sheet);
    let save_label = model.save_label(sheet);
    let password_error = model.error(sheet, Field::NewPassword);
    drop(model);

    let dialog = Dialog::ConfirmPassword;
    rsx! {
        BottomSheet {
            open,
            title: sheet.title().to_string(),
            closable: true,
            div { class: "form-plain",
                PasswordFields {
                    current: driver.inputs.get(sheet, Field::CurrentPassword),
                    new: driver.inputs.get(sheet, Field::NewPassword),
                    confirm: driver.inputs.get(sheet, Field::ConfirmPassword),
                    error: password_error,
                    forgot_off: is_loading,
                    on_forgot: move |()| driver.dispatch(Action::ForgotPassword),
                }
            }
            // Save floats at the sheet's bottom right.
            ActionDock { place: DockPlace::Sheet,
                DockAction {
                    label: save_label,
                    icon: icons::CHECK,
                    disabled: is_loading || submit_held,
                    onclick: move |()| driver.dispatch(Action::Save(sheet)),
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
