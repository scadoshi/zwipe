//! The Log out confirmation, from the menu on the web and in the app.

use dioxus::prelude::*;
use zwipe_ui::screens::account::{CANCEL, LOG_OUT, LOG_OUT_BODY};

use crate::{AlertDialog, DialogAction};

/// Asks before logging out; `on_confirm` logs out.
#[component]
pub fn LogoutDialog(open: Signal<bool>, on_confirm: Callback<()>) -> Element {
    rsx! {
        AlertDialog {
            open,
            title: LOG_OUT,
            actions: vec![
                DialogAction::Dismiss(CANCEL.into()),
                DialogAction::Confirm {
                    label: LOG_OUT.into(),
                    danger: true,
                    on_confirm,
                },
            ],
            {LOG_OUT_BODY}
        }
    }
}
