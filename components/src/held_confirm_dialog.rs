//! A destructive confirmation whose confirm button waits out a short hold: Clear maybeboard and Delete deck, on the web and in the app.

use dioxus::prelude::*;
use zwipe_ui::confirm_hold;

use crate::{ActionButton, AlertDialog, DialogAction, use_hold_countdown};

/// Asks before something that cannot be undone. The `confirm` button is disabled for [`confirm_hold::SECS`] after the dialog opens and counts them down in its label, then takes a press and runs `on_confirm` as the dialog closes. `cancel` closes the dialog at any time, and every open starts the count over. `children` is the body.
#[component]
pub fn HeldConfirmDialog(
    open: Signal<bool>,
    title: String,
    cancel: String,
    confirm: String,
    on_confirm: Callback<()>,
    children: Element,
) -> Element {
    let left = use_hold_countdown(open, confirm_hold::SECS);
    let text = confirm.clone();
    let label = use_memo(use_reactive!(|text| confirm_hold::label(&text, left())));
    let held = use_memo(move || confirm_hold::is_held(left()));
    let hold = ActionButton::new(confirm)
        .danger()
        .live_label(label)
        .disabled(held)
        .on_click(move || on_confirm.call(()));
    rsx! {
        AlertDialog {
            open,
            title,
            actions: vec![DialogAction::Dismiss(cancel), hold.into()],
            {children}
        }
    }
}
