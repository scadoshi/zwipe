//! Change username's and Change email's fields, the same on the web and in the app: the new value
//! and the password that confirms it.

use dioxus::prelude::*;
use zwipe_core::domain::user::{email, username};
use zwipe_ui::screens::account::{Field, Sheet};
use zwipe_ui::text::sentence_case;

use crate::TextInput;

/// The `<input>` attributes of a sheet's new value.
struct ValueInput {
    field: Field,
    id: &'static str,
    name: &'static str,
    input_type: Option<&'static str>,
    maxlength: usize,
}

/// The new value's input on `sheet`: an email on Change email, else a username.
fn value_input(sheet: Sheet) -> ValueInput {
    if sheet == Sheet::Email {
        ValueInput {
            field: Field::NewEmail,
            id: "new_email",
            name: "email",
            input_type: Some("email"),
            maxlength: email::MAX_LENGTH,
        }
    } else {
        ValueInput {
            field: Field::NewUsername,
            id: "new_username",
            name: "username",
            input_type: None,
            maxlength: username::MAX_LENGTH,
        }
    }
}

/// The open sheet's first field, which takes focus as it opens.
#[must_use]
pub fn change_focus(sheet: Sheet) -> &'static str {
    if sheet == Sheet::Email {
        ".bottom-sheet.show #new_email"
    } else {
        ".bottom-sheet.show #new_username"
    }
}

/// The new value over `value` and the password over `password`, each with its error line.
#[component]
pub fn ChangeFields(
    sheet: Sheet,
    value: Signal<String>,
    password: Signal<String>,
    value_error: Option<String>,
    password_error: Option<String>,
) -> Element {
    let input = value_input(sheet);
    rsx! {
        TextInput {
            value,
            id: input.id,
            input_type: input.input_type.map(str::to_owned),
            name: input.name,
            autocomplete: input.name,
            maxlength: input.maxlength,
            label: input.field.label(),
            error: value_error.as_deref().map(sentence_case),
        }
        TextInput {
            value: password,
            id: format!("{}_password", input.name),
            name: "password",
            autocomplete: "current-password",
            label: Field::Password.label(),
            input_type: "password",
            error: password_error.as_deref().map(sentence_case),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(sheet: Sheet) -> String {
        let mut dom = VirtualDom::new_with_props(
            |sheet: Sheet| {
                rsx! {
                    ChangeFields {
                        sheet,
                        value: Signal::new(String::new()),
                        password: Signal::new(String::new()),
                        value_error: None,
                        password_error: None,
                    }
                }
            },
            sheet,
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn each_sheet_asks_for_its_own_value_then_the_password() {
        let html = render(Sheet::Email);
        assert!(html.contains(r#"id="new_email""#), "{html}");
        assert!(html.contains(r#"type="email""#), "{html}");
        assert!(html.contains(r#"id="email_password""#), "{html}");
        assert!(html.find("New email") < html.find(">Password<"), "{html}");

        let html = render(Sheet::Username);
        assert!(html.contains(r#"id="new_username""#), "{html}");
        assert!(html.contains(r#"autocomplete="username""#), "{html}");
        assert!(html.contains(r#"id="username_password""#), "{html}");
        assert_eq!(
            change_focus(Sheet::Username),
            ".bottom-sheet.show #new_username"
        );
    }
}
