//! The Change username and Change email bottom sheets: one new value and the password.

use components::{ActionDock, BottomSheet, ChangeFields, DockAction, DockPlace, icons};
use dioxus::prelude::*;
use zwipe_ui::screens::account::{Action, Field, Sheet};

use super::driver::{Driver, use_field_sync};

/// The sheet that changes `sheet`'s value, Username or Email.
#[component]
pub fn ChangeFieldSheet(sheet: Sheet, open: Signal<bool>) -> Element {
    let driver: Driver = use_context();
    let field = if sheet == Sheet::Email {
        Field::NewEmail
    } else {
        Field::NewUsername
    };
    use_field_sync(&driver, sheet, field);
    use_field_sync(&driver, sheet, Field::Password);

    let model = driver.model.read();
    let is_loading = model.is_saving(sheet);
    let submit_held = model.submit_held(sheet);
    let save_label = model.save_label(sheet);
    let value_error = model.error(sheet, field);
    let password_error = model.error(sheet, Field::Password);
    drop(model);

    rsx! {
        BottomSheet {
            open,
            title: sheet.title().to_string(),
            closable: true,
            div { class: "form-plain",
                ChangeFields {
                    sheet,
                    value: driver.inputs.get(sheet, field),
                    password: driver.inputs.get(sheet, Field::Password),
                    value_error,
                    password_error,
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
    }
}
