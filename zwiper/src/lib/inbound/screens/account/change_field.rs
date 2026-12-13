//! The Change username and Change email drawers: one new value and the password.

use components::{ChangeFields, DockAction, DrawerSheet, icons, use_overlay_back};
use dioxus::prelude::*;
use zwipe_ui::screens::account::{Action, Field, Sheet};

use super::driver::{Driver, use_field_sync};

/// The drawer that changes `sheet`'s value, Username or Email.
#[component]
pub fn ChangeFieldSheet(sheet: Sheet, mut open: Signal<bool>) -> Element {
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
    let is_filled = model.is_filled(sheet);
    let save_label = model.save_label(sheet);
    let value_error = model.error(sheet, field);
    let password_error = model.error(sheet, Field::Password);
    drop(model);
    let layer = use_overlay_back(open);

    rsx! {
        DrawerSheet {
            layer: layer(),
            open,
            title: sheet.title(),
            on_close: move |()| open.set(false),
            // Save, at the drawer's bottom right.
            dock: rsx! {
                DockAction {
                    label: save_label,
                    icon: icons::CHECK,
                    disabled: is_loading || submit_held || !is_filled,
                    onclick: move |()| driver.dispatch(Action::Save(sheet)),
                }
            },
            div { class: "form-plain",
                ChangeFields {
                    sheet,
                    value: driver.inputs.get(sheet, field),
                    password: driver.inputs.get(sheet, Field::Password),
                    value_error,
                    password_error,
                }
            }
        }
    }
}
